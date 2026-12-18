//! The **Properties** dialog of a part, a standard content part or an assembly (P3B.6,
//! `intro-to-assemblies.md` A20.5, A20.10, `test-drive.md` TD9.3, TD9.5): opened from the
//! Parts list, the instance menu (Properties…), a BOM row's menu and the assembly toolbar's
//! Assembly properties.
//!
//! It shows and edits the owner's [`cadrs_core::properties`]: Name, Part number (with a
//! **Generate** button that takes the document's next sequential number), Description,
//! Revision, Vendor, Unit of measure, Category, Material (the library's), the Appearance
//! swatch, the Mass with its **Override**, an assembly's **Subassembly BOM behavior** (A20.5)
//! and the document's custom properties, with **Add property** (a name and a kind: Text,
//! Number, Boolean) under them; each custom property's pencil renames it (its values stay) and
//! its bin removes it with its values, after asking. A rename also rewrites `{old name}` in
//! Preferences › Exports' file name. **Save** writes every changed value as one undo step
//! ([`SetProperties`]); the BOM shows them at once (two-way, A20.10).
//!
//! Description, Revision, Vendor and the text and number custom properties offer the values
//! typed in them before, in any document ([`cadrs_core::property_values`], `cadrs_ui::ValueList`):
//! Save remembers each changed one, a list row's × forgets one.
//!
//! Names: the dialog `properties-dialog`; fields `props-name`, `props-part-number`,
//! `props-description`, `props-revision`, `props-vendor`, `props-unit`, `props-category`,
//! `props-material`, `props-mass-override`, `props-mass`, `props-bom-behavior`,
//! `props-custom-<id>`, `props-new-name`, `props-new-kind`, `props-new-add`,
//! `props-generate-part-number`, `props-rename-<id>`, `props-remove-<id>`; buttons `props-save`,
//! `props-cancel`. The rename dialog `rename-property-dialog` (field `rename-property-name`,
//! buttons `rename-property-ok`, `rename-property-cancel`); the remove question
//! `remove-property-dialog` (`remove-property-ok`, `remove-property-cancel`).

use std::collections::HashMap;
use std::path::PathBuf;

use bevy::prelude::*;
use bevy::text::{EditableText, FontWeight};
use bevy::ui_widgets::{Activate, observe};
use cadrs_core::material;
use cadrs_core::properties::{
    self, AddPropertyDefinition, CATEGORIES, PropertyDefId, PropertyKey, PropertyKind,
    PropertyOwner, PropertyValue, RemovePropertyDefinition, RenamePropertyDefinition,
    SetProperties, SubassemblyBom, UNITS_OF_MEASURE,
};
use cadrs_core::property_values::{PropertyValues, history_key};
use cadrs_ui::i18n::{Translated, tr, tr_with};
use cadrs_ui::prelude::*;
use cadrs_ui::{
    Button, Checkbox, CheckboxState, DialogClose, Select, SelectState, ValueForget, ValueList,
    form_row,
};

use crate::{ActiveDocument, AppState, DocumentStore};

pub struct PropertiesDialogPlugin;

impl Plugin for PropertiesDialogPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(AppState::Document), |mut commands: Commands| {
            commands.remove_resource::<PropertiesSession>();
        })
        .add_observer(on_button)
        .add_observer(on_forget);
    }
}

/// The property values remembered in the store root, read when the dialog first opens.
#[derive(Resource, Debug, Clone, Default)]
pub struct RememberedValues {
    pub values: PropertyValues,
    root: Option<PathBuf>,
}

impl RememberedValues {
    fn save(&self) {
        if let Some(root) = &self.root
            && let Err(e) = self.values.save(root)
        {
            warn!("property values: {e}");
        }
    }
}

/// A field whose values are remembered: under which name ([`history_key`]).
#[derive(Component, Debug, Clone)]
struct RememberAs(String);

fn remembered(world: &mut World) -> Mut<'_, RememberedValues> {
    if !world.contains_resource::<RememberedValues>() {
        let root = world
            .get_resource::<DocumentStore>()
            .map(|s| s.0.root().to_path_buf());
        let values = root
            .as_deref()
            .map(PropertyValues::load)
            .unwrap_or_default();
        world.insert_resource(RememberedValues { values, root });
    }
    world.resource_mut::<RememberedValues>()
}

/// The dialog's fields whose values are remembered: (field name, history name).
fn remembered_fields(doc: &cadrs_core::Document) -> Vec<(String, String)> {
    let settings = &doc.properties;
    let mut out: Vec<(String, String)> = TEXT_FIELDS
        .iter()
        .filter_map(|(k, name, _)| Some((name.to_string(), history_key(*k, settings)?)))
        .collect();
    for d in &settings.definitions {
        if matches!(d.kind, PropertyKind::Text | PropertyKind::Number)
            && let Some(h) = history_key(PropertyKey::Custom(d.id), settings)
        {
            out.push((format!("props-custom-{}", d.id.0), h));
        }
    }
    out
}

/// Gives each remembered field its list of values.
fn attach_value_lists(world: &mut World) {
    let doc = world.resource::<ActiveDocument>().doc.clone();
    let fields = remembered_fields(&doc);
    let lists: Vec<(String, String, Vec<String>)> = {
        let r = remembered(world);
        fields
            .into_iter()
            .map(|(f, h)| {
                let v = r.values.get(&h).to_vec();
                (f, h, v)
            })
            .collect()
    };
    let mut q = world.query::<(Entity, &Name)>();
    let named: HashMap<String, Entity> = q
        .iter(world)
        .filter(|(_, n)| n.as_str().starts_with("props-") && n.as_str().ends_with("-field"))
        .map(|(e, n)| (n.to_string(), e))
        .collect();
    for (field, history, values) in lists {
        if let Some(&e) = named.get(&format!("{field}-field")) {
            world.entity_mut(e).insert((
                ValueList::new(values)
                    .under(1)
                    .min_width(FIELD_W)
                    .named(field),
                RememberAs(history),
            ));
        }
    }
}

/// A list row's ×: the value is forgotten.
fn on_forget(ev: On<ValueForget>, q: Query<&RememberAs>, mut commands: Commands) {
    let Ok(RememberAs(history)) = q.get(ev.entity) else {
        return;
    };
    let (history, value) = (history.clone(), ev.value.clone());
    commands.queue(move |world: &mut World| {
        let mut r = remembered(world);
        if r.values.remove(&history, &value) {
            r.save();
        }
    });
}

/// The open Properties dialog: whose, and what was typed before it was rebuilt (a property
/// added).
#[derive(Resource, Debug, Clone)]
pub struct PropertiesSession {
    pub owner: PropertyOwner,
    draft: HashMap<String, String>,
}

#[derive(Component)]
struct PropsDialog;

const LABEL_W: f32 = 180.0;
/// Every value field's width (text fields and selects alike), so their edges line up; a
/// field's extra button (Generate) sits after it.
const FIELD_W: f32 = 290.0;
/// The Add property row's Add button.
const ADD_W: f32 = 48.0;

/// The text fields: (key, field name, label's catalog key).
const TEXT_FIELDS: [(PropertyKey, &str, &str); 5] = [
    (PropertyKey::Name, "props-name", "common-name"),
    (
        PropertyKey::PartNumber,
        "props-part-number",
        "shell-props-part-number",
    ),
    (
        PropertyKey::Description,
        "props-description",
        "common-description",
    ),
    (
        PropertyKey::Revision,
        "props-revision",
        "shell-props-revision",
    ),
    (PropertyKey::Vendor, "props-vendor", "shell-props-vendor"),
];

/// The materials offered: none, the bundled library, the document's libraries.
fn materials(doc: &cadrs_core::Document) -> Vec<material::Material> {
    let mut out: Vec<material::Material> = material::LIBRARY.iter().map(|m| m.material()).collect();
    for l in &doc.material_libraries {
        for m in &l.materials {
            if let Some(x) = l.material(&m.name) {
                out.push(x);
            }
        }
    }
    out
}

/// A part's default name comes from its studio's rebuild.
fn build_of(
    world: &mut World,
    element: cadrs_core::ElementId,
) -> Option<std::sync::Arc<cadrs_core::rebuild::Build>> {
    let doc = world.get_resource::<ActiveDocument>()?.doc.clone();
    world
        .resource_mut::<crate::assembly::AssemblyParts>()
        .build(&doc, element)
}

/// Opens the dialog for `owner`.
pub fn open_properties_dialog(world: &mut World, owner: PropertyOwner) {
    world.insert_resource(PropertiesSession {
        owner,
        draft: HashMap::new(),
    });
    spawn(world);
}

/// Opens it for the owner of an instance of the active assembly.
pub fn open_for_instance(world: &mut World, instance: cadrs_core::assembly::InstanceId) {
    let Some(source) = world.get_resource::<ActiveDocument>().and_then(|d| {
        d.active_element()?
            .assembly_model()?
            .instance(instance)
            .map(|i| i.source)
    }) else {
        return;
    };
    open_properties_dialog(world, source.into());
}

fn close(world: &mut World) {
    let mut q = world.query_filtered::<Entity, With<PropsDialog>>();
    for e in q.iter(world).collect::<Vec<_>>() {
        world.trigger(DialogClose { entity: e });
    }
    world.remove_resource::<PropertiesSession>();
}

/// The text typed in a field (`<name>-field`).
fn field_texts(world: &mut World) -> HashMap<String, String> {
    let mut q = world.query::<(&Name, &EditableText)>();
    q.iter(world)
        .filter_map(|(n, t)| {
            n.as_str()
                .strip_prefix("props-")
                .and_then(|x| x.strip_suffix("-field"))
                .map(|x| (format!("props-{x}"), t.value().to_string()))
        })
        .collect()
}

fn selects(world: &mut World) -> HashMap<String, usize> {
    let mut q = world.query::<(&Name, &SelectState)>();
    q.iter(world)
        .filter(|(n, _)| n.as_str().starts_with("props-"))
        .map(|(n, s)| (n.to_string(), s.selected))
        .collect()
}

fn checks(world: &mut World) -> HashMap<String, bool> {
    let mut q = world.query::<(&Name, &CheckboxState)>();
    q.iter(world)
        .filter(|(n, _)| n.as_str().starts_with("props-"))
        .map(|(n, s)| (n.to_string(), s.checked))
        .collect()
}

/// Everything the dialog shows now, as text by field name (the draft wins over the document).
fn values(
    world: &mut World,
    owner: PropertyOwner,
    draft: &HashMap<String, String>,
) -> HashMap<String, String> {
    let build = build_of(world, owner.element());
    let doc = &world.resource::<ActiveDocument>().doc;
    let mut v: HashMap<String, String> = HashMap::new();
    for (k, name, _) in TEXT_FIELDS {
        v.insert(
            name.into(),
            properties::typed(doc, owner, k, build.as_deref()),
        );
    }
    v.insert(
        "props-unit".into(),
        properties::typed(doc, owner, PropertyKey::UnitOfMeasure, None),
    );
    v.insert(
        "props-category".into(),
        properties::typed(doc, owner, PropertyKey::Category, None),
    );
    v.insert(
        "props-material".into(),
        properties::typed(doc, owner, PropertyKey::Material, None),
    );
    v.insert(
        "props-bom-behavior".into(),
        properties::typed(doc, owner, PropertyKey::BomBehavior, None),
    );
    for d in &doc.properties.definitions {
        v.insert(
            format!("props-custom-{}", d.id.0),
            properties::typed(doc, owner, PropertyKey::Custom(d.id), None),
        );
    }
    for (k, x) in draft {
        v.insert(k.clone(), x.clone());
    }
    v
}

fn spawn(world: &mut World) {
    let Some(session) = world.get_resource::<PropertiesSession>().cloned() else {
        return;
    };
    let owner = session.owner;
    // Rebuilt (a property added): the old one goes first.
    let mut q = world.query_filtered::<Entity, With<PropsDialog>>();
    for e in q.iter(world).collect::<Vec<_>>() {
        world.entity_mut(e).despawn();
    }
    let v = values(world, owner, &session.draft);
    let build = build_of(world, owner.element());
    let doc = world.resource::<ActiveDocument>().doc.clone();
    let units = doc.units;
    let mass_now = properties::mass(&doc, owner, &mut |e| build_of(world, e));
    let own = properties::properties(&doc, owner);
    let appearance = properties::appearance(&doc, owner, build.as_deref());
    let is_asm = owner.is_assembly();
    let is_std = matches!(owner, PropertyOwner::Part { element, .. } if doc.standard_part(element).is_some());
    let mats = materials(&doc);
    let defs = doc.properties.definitions.clone();
    let title = tr(if is_asm {
        "shell-props-assembly-title"
    } else {
        "shell-props-part-title"
    });
    let override_on = session
        .draft
        .get("props-mass-override")
        .map(|x| x == "true")
        .unwrap_or(own.mass_override.is_some());
    let mass_text = session.draft.get("props-mass").cloned().unwrap_or_else(|| {
        mass_now
            .map(|m| format!("{:.*}", units.decimals as usize, m / units.mass.kg()))
            .unwrap_or_default()
    });
    let theme = world.resource::<Theme>().clone();
    let (tb, tf) = (theme.clone(), theme.clone());
    let mut commands = world.commands();
    commands.spawn((
        Dialog::new("properties-dialog")
            .title(title)
            .width(600.0)
            .body(move |b| {
                let t = &tb;
                let text_row = |b: &mut ChildSpawner,
                                name: &'static str,
                                label: &str,
                                value: String,
                                disabled: bool| {
                    b.spawn(form_row(t, format!("{name}-row"), label, LABEL_W))
                        .with_children(|r| {
                            r.spawn(
                                TextInput::new(name)
                                    .value(value)
                                    .width(Val::Px(FIELD_W))
                                    .height(26.0)
                                    .disabled(disabled)
                                    .build(t),
                            );
                        });
                };
                for (key, name, label) in TEXT_FIELDS {
                    let label = &tr(label);
                    let value = v.get(name).cloned().unwrap_or_default();
                    if key == PropertyKey::PartNumber {
                        b.spawn(form_row(t, "props-part-number-row", label, LABEL_W))
                            .with_children(|r| {
                                r.spawn(
                                    TextInput::new(name)
                                        .value(value)
                                        .width(Val::Px(FIELD_W))
                                        .height(26.0)
                                        .build(t),
                                );
                                r.spawn(
                                    IconButton::new("props-generate-part-number", "tag-new")
                                        .tooltip(tr("shell-props-generate-part-number"))
                                        .build(t),
                                );
                            });
                    } else if key == PropertyKey::Description {
                        // Combined values (#494): the empty field shows how to write one.
                        b.spawn(form_row(t, "props-description-row", label, LABEL_W))
                            .with_children(|r| {
                                r.spawn(
                                    TextInput::new(name)
                                        .value(value)
                                        .placeholder(tr("shell-props-combined-placeholder"))
                                        .width(Val::Px(FIELD_W))
                                        .height(26.0)
                                        .build(t),
                                );
                            });
                    } else {
                        text_row(b, name, label, value, false);
                    }
                }
                // Unit of measure and Category.
                let unit = v.get("props-unit").cloned().unwrap_or_default();
                let mut s = Select::new("props-unit").width(Val::Px(FIELD_W)).bordered();
                for u in UNITS_OF_MEASURE {
                    s = s.option(u, true);
                }
                let sel = UNITS_OF_MEASURE
                    .iter()
                    .position(|u| *u == unit)
                    .unwrap_or(0);
                b.spawn(form_row(
                    t,
                    "props-unit-row",
                    tr("shell-props-unit-of-measure"),
                    LABEL_W,
                ))
                .with_children(|r| fixed(r.spawn(s.selected(sel).build(t))));
                let cat = v.get("props-category").cloned().unwrap_or_default();
                let mut cats: Vec<String> = vec![String::new()];
                cats.extend(CATEGORIES.iter().map(|c| c.to_string()));
                if !cats.contains(&cat) {
                    cats.push(cat.clone());
                }
                let mut s = Select::new("props-category")
                    .width(Val::Px(FIELD_W))
                    .bordered();
                for c in &cats {
                    s = s.option(
                        if c.is_empty() {
                            "–".to_string()
                        } else {
                            c.clone()
                        },
                        true,
                    );
                }
                let sel = cats.iter().position(|c| *c == cat).unwrap_or(0);
                b.spawn(form_row(
                    t,
                    "props-category-row",
                    tr("shell-props-category"),
                    LABEL_W,
                ))
                .with_children(|r| fixed(r.spawn(s.selected(sel).build(t))));
                if !is_asm {
                    // Material: none or a library material (Assign material… has the rest).
                    let now = v.get("props-material").cloned().unwrap_or_default();
                    let mut s = Select::new("props-material")
                        .width(Val::Px(FIELD_W))
                        .bordered();
                    s = s.option(tr("shell-props-no-material"), true);
                    let mut sel = 0;
                    for (i, m) in mats.iter().enumerate() {
                        s = s.option(m.name.clone(), true);
                        if m.name == now {
                            sel = i + 1;
                        }
                    }
                    b.spawn(form_row(
                        t,
                        "props-material-row",
                        tr("common-material"),
                        LABEL_W,
                    ))
                    .with_children(|r| fixed(r.spawn(s.selected(sel).build(t))));
                    // Appearance: its colour (Edit appearance… changes it).
                    b.spawn(form_row(
                        t,
                        "props-appearance-row",
                        tr("shell-props-appearance"),
                        LABEL_W,
                    ))
                    .with_children(|r| {
                        let c = appearance
                            .map(|a| Color::srgba_u8(a.rgb[0], a.rgb[1], a.rgb[2], a.alpha))
                            .unwrap_or(Color::NONE);
                        r.spawn((
                            Name::new("props-appearance"),
                            Node {
                                width: Val::Px(40.0),
                                height: Val::Px(18.0),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(c),
                            cadrs_ui::KeepFill,
                            BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.3)),
                        ));
                        let hex = appearance
                            .map(|a| format!("#{:02X}{:02X}{:02X}", a.rgb[0], a.rgb[1], a.rgb[2]))
                            .unwrap_or_default();
                        r.spawn(t.text(hex, t.font_base, FontWeight::NORMAL, t.muted_foreground));
                    });
                }
                // Mass: computed, or the override typed.
                b.spawn(form_row(
                    t,
                    "props-mass-row",
                    tr_with("shell-props-mass", &[("unit", units.mass.symbol())]),
                    LABEL_W,
                ))
                .with_children(|r| {
                    r.spawn(
                        TextInput::new("props-mass")
                            .value(mass_text)
                            .width(Val::Px(FIELD_W))
                            .height(26.0)
                            .build(t),
                    );
                });
                b.spawn(form_row(t, "props-mass-override-row", "", LABEL_W))
                    .with_children(|r| {
                        r.spawn(
                            Checkbox::new("props-mass-override")
                                .label(tr("shell-props-mass-override"))
                                .checked(override_on)
                                .build(t),
                        );
                    });
                if is_asm {
                    let now = v.get("props-bom-behavior").cloned().unwrap_or_default();
                    let mut s = Select::new("props-bom-behavior")
                        .width(Val::Px(FIELD_W))
                        .bordered();
                    for b in SubassemblyBom::ALL {
                        s = s.option(b.label(), true);
                    }
                    let sel = SubassemblyBom::ALL
                        .iter()
                        .position(|b| b.label() == now)
                        .unwrap_or(0);
                    b.spawn(form_row(
                        t,
                        "props-bom-behavior-row",
                        tr("shell-props-bom-behavior"),
                        LABEL_W,
                    ))
                    .with_children(|r| fixed(r.spawn(s.selected(sel).build(t))));
                }
                if is_std {
                    b.spawn((
                        t.text(
                            tr("shell-props-standard-content"),
                            t.font_sm,
                            FontWeight::NORMAL,
                            t.muted_foreground,
                        ),
                        Translated("shell-props-standard-content"),
                    ));
                }
                // Custom properties of the document.
                if !defs.is_empty() {
                    b.spawn((
                        t.text(
                            tr("shell-props-custom"),
                            t.font_base,
                            FontWeight::BOLD,
                            t.foreground,
                        ),
                        Translated("shell-props-custom"),
                        Node {
                            margin: UiRect::top(Val::Px(4.0)),
                            ..default()
                        },
                    ));
                }
                for d in &defs {
                    let name = format!("props-custom-{}", d.id.0);
                    let value = v.get(&name).cloned().unwrap_or_default();
                    let label = format!("{} ({})", d.name, d.kind.label());
                    match &d.kind {
                        PropertyKind::Boolean | PropertyKind::List(_) => {
                            let choices: Vec<String> = match &d.kind {
                                PropertyKind::List(c) => c.clone(),
                                _ => vec!["true".into(), "false".into()],
                            };
                            let mut s = Select::new(name.clone())
                                .width(Val::Px(FIELD_W))
                                .bordered()
                                .option("–", true);
                            for c in &choices {
                                s = s.option(c.clone(), true);
                            }
                            let sel = choices
                                .iter()
                                .position(|c| *c == value)
                                .map_or(0, |i| i + 1);
                            b.spawn(form_row(t, format!("{name}-row"), label, LABEL_W))
                                .with_children(|r| {
                                    fixed(r.spawn(s.selected(sel).build(t)));
                                    definition_buttons(r, t, d.id);
                                });
                        }
                        _ => {
                            b.spawn(form_row(t, format!("{name}-row"), label, LABEL_W))
                                .with_children(|r| {
                                    r.spawn(
                                        TextInput::new(name.clone())
                                            .value(value)
                                            .width(Val::Px(FIELD_W))
                                            .height(26.0)
                                            .build(t),
                                    );
                                    definition_buttons(r, t, d.id);
                                });
                        }
                    }
                }
                // Add property: a name and a kind.
                b.spawn(form_row(
                    t,
                    "props-new-row",
                    tr("shell-props-add-property"),
                    LABEL_W,
                ))
                .with_children(|r| {
                    // Name, kind and Add together as wide as a field.
                    r.spawn(
                        TextInput::new("props-new-name")
                            .placeholder(tr("common-name"))
                            .width(Val::Px(FIELD_W - 90.0 - ADD_W - 24.0))
                            .height(26.0)
                            .build(t),
                    );
                    fixed(
                        r.spawn(
                            Select::new("props-new-kind")
                                .width(Val::Px(90.0))
                                .bordered()
                                .option(tr("common-text"), true)
                                .option(tr("shell-props-kind-number"), true)
                                .option(tr("shell-props-kind-boolean"), true)
                                .build(t),
                        ),
                    );
                    r.spawn(
                        Button::new("props-new-add")
                            .label(tr("common-add"))
                            .small()
                            .build(t),
                    )
                    .entry::<Node>()
                    .and_modify(|mut n| {
                        n.width = Val::Px(ADD_W);
                        n.justify_content = JustifyContent::Center;
                    });
                });
            })
            .footer(move |f| {
                let t = &tf;
                f.spawn(
                    Button::new("props-save")
                        .label(tr("common-save"))
                        .primary()
                        .build(t),
                );
                f.spawn(
                    Button::new("props-cancel")
                        .label(tr("common-cancel"))
                        .build(t),
                );
            })
            .build(&theme),
        PropsDialog,
        DespawnOnExit(AppState::Document),
        observe(|_: On<DialogClose>, mut commands: Commands| {
            commands.remove_resource::<PropertiesSession>();
        }),
    ));
    world.flush();
    attach_value_lists(world);
}

fn on_button(a: On<Activate>, q: Query<&Name>, mut commands: Commands) {
    let Ok(n) = q.get(a.entity) else { return };
    match n.as_str() {
        "props-save" => commands.queue(save),
        "props-cancel" => commands.queue(close),
        "props-new-add" => commands.queue(add_property),
        "props-generate-part-number" => commands.queue(generate_part_number),
        n => {
            let id = |p: &str| n.strip_prefix(p)?.parse().ok().map(PropertyDefId);
            if let Some(id) = id("props-rename-") {
                commands.queue(move |w: &mut World| ask_rename(w, id));
            } else if let Some(id) = id("props-remove-") {
                commands.queue(move |w: &mut World| ask_remove(w, id));
            }
        }
    }
}

/// A custom property row's Rename and Remove buttons.
fn definition_buttons(r: &mut ChildSpawner, t: &Theme, id: PropertyDefId) {
    r.spawn(
        IconButton::new(format!("props-rename-{}", id.0), "edit")
            .tooltip(tr("shell-props-rename-property"))
            .build(t),
    );
    r.spawn(
        IconButton::new(format!("props-remove-{}", id.0), "delete")
            .tooltip(tr("shell-props-remove-property"))
            .build(t),
    );
}

#[derive(Component)]
struct RenameDialog(PropertyDefId);

#[derive(Component)]
struct RenameError;

#[derive(Component)]
struct RemoveDialog(PropertyDefId);

fn close_with<C: Component>(world: &mut World) {
    let mut q = world.query_filtered::<Entity, With<C>>();
    for e in q.iter(world).collect::<Vec<_>>() {
        world.trigger(DialogClose { entity: e });
    }
}

/// Rename: asks for the new name, the current one given.
fn ask_rename(world: &mut World, id: PropertyDefId) {
    let Some(current) = world
        .resource::<ActiveDocument>()
        .doc
        .properties
        .definition(id)
        .map(|d| d.name.clone())
    else {
        return;
    };
    close_with::<RenameDialog>(world);
    let theme = world.resource::<Theme>().clone();
    let (tb, tf) = (theme.clone(), theme.clone());
    world.spawn((
        Dialog::new("rename-property-dialog")
            .title(tr("shell-props-rename-property"))
            .width(380.0)
            .body(move |b| {
                let t = &tb;
                b.spawn(
                    TextInput::new("rename-property-name")
                        .value(current)
                        .width(Val::Percent(100.0))
                        .height(26.0)
                        .select_all_on_focus()
                        .autofocus()
                        .build(t),
                );
                b.spawn((
                    Text::new(""),
                    t.font(t.font_sm, FontWeight::NORMAL),
                    TextColor(t.danger),
                    RenameError,
                ));
            })
            .footer(move |f| {
                let t = &tf;
                f.spawn((
                    Button::new("rename-property-ok")
                        .label(tr("common-rename"))
                        .primary()
                        .build(t),
                    observe(|_: On<Activate>, mut commands: Commands| {
                        commands.queue(rename_property);
                    }),
                ));
                f.spawn((
                    Button::new("rename-property-cancel")
                        .label(tr("common-cancel"))
                        .build(t),
                    observe(|_: On<Activate>, mut commands: Commands| {
                        commands.queue(close_with::<RenameDialog>);
                    }),
                ));
            })
            .build(&theme),
        RenameDialog(id),
        DespawnOnExit(AppState::Document),
    ));
}

/// The rename dialog's OK: the definition gets the typed name (its own undo step) and the
/// Properties dialog is rebuilt with it, keeping what was typed there.
fn rename_property(world: &mut World) {
    let mut q = world.query::<&RenameDialog>();
    let Some(id) = q.iter(world).next().map(|d| d.0) else {
        return;
    };
    let mut q = world.query::<(&Name, &EditableText)>();
    let name = q
        .iter(world)
        .find(|(n, _)| n.as_str() == "rename-property-name-field")
        .map(|(_, t)| t.value().to_string())
        .unwrap_or_default();
    let draft = read_draft(world);
    let old = world
        .resource::<ActiveDocument>()
        .doc
        .properties
        .definition(id)
        .map(|d| d.name.clone())
        .unwrap_or_default();
    let result = world
        .resource_mut::<ActiveDocument>()
        .execute(&RenamePropertyDefinition {
            id,
            name: name.clone(),
        });
    if let Err(e) = result {
        let mut q = world.query_filtered::<&mut Text, With<RenameError>>();
        for mut t in q.iter_mut(world) {
            t.0 = e.to_string();
        }
        return;
    }
    close_with::<RenameDialog>(world);
    // The export file name is the person's, so it follows outside the document's undo.
    if let Some(mut exports) = world
        .get_resource::<crate::auto_export::AutoExports>()
        .map(|e| e.0.clone())
        && let Some(n) = properties::rename_reference(&exports.name, &old, name.trim())
    {
        exports.name = n;
        crate::auto_export::set(world, exports);
    }
    rebuild(world, draft);
}

/// Remove: asks first, since the values go with it.
fn ask_remove(world: &mut World, id: PropertyDefId) {
    let Some(name) = world
        .resource::<ActiveDocument>()
        .doc
        .properties
        .definition(id)
        .map(|d| d.name.clone())
    else {
        return;
    };
    close_with::<RemoveDialog>(world);
    let theme = world.resource::<Theme>().clone();
    let (tb, tf) = (theme.clone(), theme.clone());
    let question = tr_with("shell-props-remove-property-question", &[("name", &name)]);
    world.spawn((
        Dialog::new("remove-property-dialog")
            .title(tr("shell-props-remove-property"))
            .width(420.0)
            .body(move |b| {
                b.spawn((
                    Text::new(question),
                    tb.font(tb.font_base, FontWeight::NORMAL),
                    TextColor(tb.foreground),
                ));
            })
            .footer(move |f| {
                let t = &tf;
                f.spawn((
                    Button::new("remove-property-ok")
                        .label(tr("common-remove"))
                        .danger()
                        .build(t),
                    observe(|_: On<Activate>, mut commands: Commands| {
                        commands.queue(remove_property);
                    }),
                ));
                f.spawn((
                    Button::new("remove-property-cancel")
                        .label(tr("common-cancel"))
                        .build(t),
                    observe(|_: On<Activate>, mut commands: Commands| {
                        commands.queue(close_with::<RemoveDialog>);
                    }),
                ));
            })
            .build(&theme),
        RemoveDialog(id),
        DespawnOnExit(AppState::Document),
    ));
}

/// The remove question's Remove: the definition and its values go (one undo step).
fn remove_property(world: &mut World) {
    let mut q = world.query::<&RemoveDialog>();
    let Some(id) = q.iter(world).next().map(|d| d.0) else {
        return;
    };
    close_with::<RemoveDialog>(world);
    let mut draft = read_draft(world);
    draft.remove(&format!("props-custom-{}", id.0));
    if let Err(e) = world
        .resource_mut::<ActiveDocument>()
        .execute(&RemovePropertyDefinition { id })
    {
        warn!("property: {e}");
        return;
    }
    rebuild(world, draft);
}

/// Rebuilds the Properties dialog, if still open, with `draft` typed in it.
fn rebuild(world: &mut World, mut draft: HashMap<String, String>) {
    draft.remove("props-new-name");
    let Some(mut s) = world.get_resource_mut::<PropertiesSession>() else {
        return;
    };
    s.draft = draft;
    spawn(world);
}

/// What the dialog's fields hold now, as a draft (kept when it is rebuilt).
fn read_draft(world: &mut World) -> HashMap<String, String> {
    let mut d = field_texts(world);
    let doc = world.resource::<ActiveDocument>().doc.clone();
    let sel = selects(world);
    if let Some(i) = sel.get("props-unit") {
        d.insert(
            "props-unit".into(),
            UNITS_OF_MEASURE.get(*i).unwrap_or(&"Each").to_string(),
        );
    }
    if let Some(i) = sel.get("props-material") {
        let mats = materials(&doc);
        d.insert(
            "props-material".into(),
            if *i == 0 {
                String::new()
            } else {
                mats.get(i - 1).map(|m| m.name.clone()).unwrap_or_default()
            },
        );
    }
    if let Some(i) = sel.get("props-bom-behavior") {
        d.insert(
            "props-bom-behavior".into(),
            SubassemblyBom::ALL
                .get(*i)
                .copied()
                .unwrap_or_default()
                .label()
                .to_string(),
        );
    }
    for def in &doc.properties.definitions {
        let name = format!("props-custom-{}", def.id.0);
        if let Some(i) = sel.get(&name) {
            let choices: Vec<String> = match &def.kind {
                PropertyKind::List(c) => c.clone(),
                _ => vec!["true".into(), "false".into()],
            };
            d.insert(
                name,
                if *i == 0 {
                    String::new()
                } else {
                    choices.get(i - 1).cloned().unwrap_or_default()
                },
            );
        }
    }
    // The category select: its options are rebuilt from the text.
    if let Some(i) = sel.get("props-category") {
        let mut q = world.query::<(&Name, &SelectState)>();
        if let Some((_, s)) = q.iter(world).find(|(n, _)| n.as_str() == "props-category") {
            let label = s.options.get(*i).map(|o| o.0.clone()).unwrap_or_default();
            d.insert(
                "props-category".into(),
                if label == "–" { String::new() } else { label },
            );
        }
    }
    if let Some(c) = checks(world).get("props-mass-override") {
        d.insert("props-mass-override".into(), c.to_string());
    }
    d
}

/// Add property: a new custom property definition (its own undo step); the dialog is rebuilt
/// with it, keeping what was typed.
fn add_property(world: &mut World) {
    let mut draft = read_draft(world);
    let name = draft.remove("props-new-name").unwrap_or_default();
    let kind = match selects(world).get("props-new-kind") {
        Some(1) => PropertyKind::Number,
        Some(2) => PropertyKind::Boolean,
        _ => PropertyKind::Text,
    };
    let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
        return;
    };
    if let Err(e) = doc.execute(&AddPropertyDefinition { name, kind }) {
        warn!("property: {e}");
        return;
    }
    if let Some(mut s) = world.get_resource_mut::<PropertiesSession>() {
        s.draft = draft;
    }
    spawn(world);
}

/// Generate: the document's next free sequential part number, into the field (saved with Save),
/// after asking when the field has one.
fn generate_part_number(world: &mut World) {
    let current = read_draft(world)
        .get("props-part-number")
        .map(|n| n.trim().to_string())
        .unwrap_or_default();
    if current.is_empty() {
        put_next_part_number(world);
    } else {
        crate::copy_part_numbers::ask_overwrite(world, &current, put_next_part_number);
    }
}

fn put_next_part_number(world: &mut World) {
    let Some(s) = world.get_resource::<PropertiesSession>().cloned() else {
        return;
    };
    let mut draft = read_draft(world);
    let doc = world.resource::<ActiveDocument>().doc.clone();
    // As if the part had none.
    let mut probe = doc.clone();
    let _ = properties::set(
        &mut probe,
        s.owner,
        PropertyKey::PartNumber,
        &PropertyValue::Text(String::new()),
    );
    let cmd = crate::part_numbering::command(world, vec![s.owner]);
    let plan = cmd.plan(&probe);
    if let Some((_, n)) = plan.first() {
        // Given once shown: Generate again, or Cancel, doesn't give it again.
        crate::part_numbering::given_up_to(world, cmd.next(&probe));
        draft.insert("props-part-number".into(), n.clone());
        if let Some(mut s) = world.get_resource_mut::<PropertiesSession>() {
            s.draft = draft;
        }
        spawn(world);
    }
}

/// Save: every changed value, one undo step.
fn save(world: &mut World) {
    let Some(s) = world.get_resource::<PropertiesSession>().cloned() else {
        return;
    };
    let owner = s.owner;
    let draft = read_draft(world);
    let now = values(world, owner, &HashMap::new());
    let doc = world.resource::<ActiveDocument>().doc.clone();
    let units = doc.units;
    let mut out: Vec<(PropertyKey, PropertyValue)> = Vec::new();
    let changed = |name: &str| {
        draft
            .get(name)
            .is_some_and(|x| now.get(name).is_none_or(|y| x.trim() != y.trim()))
    };
    for (key, name, _) in TEXT_FIELDS {
        if changed(name) {
            out.push((key, PropertyValue::Text(draft[name].clone())));
        }
    }
    if changed("props-unit") {
        out.push((
            PropertyKey::UnitOfMeasure,
            PropertyValue::Text(draft["props-unit"].clone()),
        ));
    }
    if changed("props-category") {
        out.push((
            PropertyKey::Category,
            PropertyValue::Text(draft["props-category"].clone()),
        ));
    }
    if changed("props-material") {
        let m = materials(&doc)
            .into_iter()
            .find(|m| m.name == draft["props-material"]);
        out.push((PropertyKey::Material, PropertyValue::Material(m)));
    }
    if changed("props-bom-behavior") {
        let b = SubassemblyBom::ALL
            .iter()
            .copied()
            .find(|b| b.label() == draft["props-bom-behavior"])
            .unwrap_or_default();
        out.push((PropertyKey::BomBehavior, PropertyValue::BomBehavior(b)));
    }
    for d in &doc.properties.definitions {
        let name = format!("props-custom-{}", d.id.0);
        if changed(&name) {
            out.push((
                PropertyKey::Custom(d.id),
                PropertyValue::Text(draft[&name].clone()),
            ));
        }
    }
    // The mass override: on with a value, or off.
    let was = properties::properties(&doc, owner).mass_override;
    let on = draft
        .get("props-mass-override")
        .is_some_and(|x| x == "true");
    let typed = draft
        .get("props-mass")
        .and_then(|x| x.split_whitespace().next()?.parse::<f64>().ok())
        .map(|v| v * units.mass.kg());
    let want = if on { typed } else { None };
    let differs = match (was, want) {
        (Some(a), Some(b)) => (a - b).abs() > 1e-9 * a.abs().max(1e-9),
        (None, None) => false,
        _ => true,
    };
    if differs {
        out.push((PropertyKey::Mass, PropertyValue::Mass(want)));
    }
    let typed: Vec<(String, String)> = remembered_fields(&doc)
        .into_iter()
        .filter(|(f, _)| changed(f))
        .map(|(f, h)| (h, draft[&f].clone()))
        .collect();
    if !out.is_empty()
        && let Some(mut d) = world.get_resource_mut::<ActiveDocument>()
        && let Err(e) = d.execute(&SetProperties {
            owners: vec![owner],
            values: out,
            label: "Edit properties".into(),
        })
    {
        warn!("properties: {e}");
        return;
    }
    let mut r = remembered(world);
    let mut any = false;
    for (h, v) in &typed {
        any |= r.values.record(h, v);
    }
    if any {
        r.save();
    }
    close(world);
}

/// A select keeps its given width (selects grow to fill their row by default), so it lines up
/// with the text fields.
fn fixed(mut e: EntityWorldMut) {
    if let Some(mut n) = e.get_mut::<Node>() {
        n.flex_grow = 0.0;
    }
}
