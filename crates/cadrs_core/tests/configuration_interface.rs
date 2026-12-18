//! What a configured studio offers those who use it ([`cadrs_core::configuration::interface`]),
//! on the plate of [`cadrs_core::samples::with_hole`] with its thickness a Value input.
#![cfg(feature = "brep")]

use cadrs_core::assembly::commands::InsertInstance;
use cadrs_core::assembly::{Instance, InstanceId, InstanceSource, Pose};
use cadrs_core::commands::{AddElement, NewElementKind};
use cadrs_core::configuration::{
    Access, ConfigChange, ConfigInput, ConfigValues, Configuration, ConfigureInstances,
    EditConfiguration, EditOwnPreset, ExposeParameter, InputKind, InputValue,
    InstanceConfiguration, Offer, OwnPresetEdit, ParamTarget, Preset, SetInstanceConfiguration,
    ShowPreset, ValueKind, ValueLimits, own_presets,
};
use cadrs_core::document::Document;
use cadrs_core::samples::gear_cover::DocHistory;
use cadrs_core::samples::with_hole::{self as wh, PLATE, PLATE_PART};
use cadrs_core::{Command, ConfigInputId, ElementId, History, rebuild};
use cadrs_sketch::units::{LengthUnit, Units};

struct Doc {
    d: Document,
    h: History,
    el: ElementId,
    asm: ElementId,
}

impl Doc {
    /// "Thick" (1 to 40 mm, 10) reading Extrude 1's depth, "Count" (a whole number, 1 to 12)
    /// and "Grade"; presets "Thin" (5 mm, 4) and "Thick" (20 mm, 8, High).
    fn new() -> Self {
        let mut d = Document::new("Engine");
        let el = d.elements[0].id;
        let mut h = History::default();
        wh::build_in(&mut DocHistory(&mut d, &mut h), el).unwrap();
        let mut s = Self {
            d,
            h,
            el,
            asm: ElementId::new(),
        };
        s.run(&ExposeParameter {
            element: el,
            input: ConfigInputId::new(),
            target: ParamTarget::Field {
                feature: PLATE,
                label: "Depth".into(),
                occurrence: 0,
            },
            name: "Thick".into(),
        });
        s.edit(|c| {
            limits(c, "Thick", Some(1.0), Some(40.0), false);
            c.inputs
                .push(ConfigInput::value("Count", ValueKind::Number, 4.0));
            limits(c, "Count", Some(1.0), Some(12.0), true);
            c.inputs.push(ConfigInput::list("Grade", &["Low", "High"]));
            let (thin, thick) = (
                vals(c, &[("Thick", 5.0), ("Count", 4.0)], None),
                vals(c, &[("Thick", 20.0), ("Count", 8.0)], Some("High")),
            );
            c.presets = vec![Preset::new("Thin", thin), Preset::new("Thick", thick)];
        })
        .unwrap();
        let asm = s.asm;
        s.run(&AddElement {
            id: asm,
            kind: NewElementKind::Assembly,
            name: None,
            after: None,
        });
        s
    }

    #[track_caller]
    fn run(&mut self, cmd: &dyn Command) {
        self.h.execute(&mut self.d, cmd).unwrap();
    }

    fn refused(&mut self, cmd: &dyn Command) -> String {
        let before = self.d.clone();
        let e = self.h.execute(&mut self.d, cmd).unwrap_err().to_string();
        assert_eq!(before, self.d, "a refused command changed the document");
        e
    }

    fn cfg(&self) -> &Configuration {
        &self.d.element(self.el).unwrap().configuration
    }

    fn edit(&mut self, f: impl FnOnce(&mut Configuration)) -> Result<(), String> {
        let mut c = self.cfg().clone();
        f(&mut c);
        self.h
            .execute(
                &mut self.d,
                &EditConfiguration {
                    element: self.el,
                    configuration: c,
                    label: "Edit".into(),
                },
            )
            .map_err(|e| e.to_string())
    }

    fn insert(&mut self, c: Option<InstanceConfiguration>) -> InstanceId {
        let i = self.instance(c);
        let id = i.id;
        let element = self.asm;
        self.run(&InsertInstance {
            element,
            instance: i,
        });
        id
    }

    fn instance(&self, c: Option<InstanceConfiguration>) -> Instance {
        let source = InstanceSource::Part {
            element: self.el,
            part: PLATE_PART,
        };
        let mut i = Instance::new(InstanceId::new(), source, Pose::default());
        i.configuration = c;
        i
    }

    fn change(&self, id: InstanceId, changes: Vec<ConfigChange>) -> ConfigureInstances {
        ConfigureInstances {
            assembly: self.asm,
            instances: vec![id],
            changes,
        }
    }

    fn set(&self, name: &str, x: f64) -> ConfigChange {
        ConfigChange::Input(
            self.cfg().input_named(name).unwrap().id,
            InputValue::Number(x),
        )
    }

    fn preset(&self, name: &str) -> ConfigChange {
        ConfigChange::Preset(
            self.cfg()
                .presets
                .iter()
                .find(|p| p.name == name)
                .unwrap()
                .id,
        )
    }

    fn of(&self, id: InstanceId) -> &Instance {
        let a = self.d.element(self.asm).unwrap().assembly_model().unwrap();
        a.instance(id).unwrap()
    }

    /// The plate's thickness as the instance is built.
    #[track_caller]
    fn thick(&self, id: InstanceId) -> f64 {
        let copy = self.d.element(self.of(id).source.element()).unwrap();
        let b = rebuild::build(&copy.active_features());
        assert!(b.errors.is_empty(), "{:?}", b.errors);
        assert!(b.part(PLATE_PART).is_some());
        copy.feature(PLATE).unwrap().extrude().unwrap().depth
    }

    /// The preset it shows, and whether it is modified.
    fn shown(&self, id: InstanceId) -> Option<(String, bool)> {
        let own = own_presets(&self.d, self.el);
        let choice = self.of(id).configuration.as_ref().unwrap().choice();
        self.cfg()
            .preset_of(&own, &choice)
            .map(|(p, m)| (p.name.clone(), m))
    }
}

fn limits(c: &mut Configuration, name: &str, lo: Option<f64>, hi: Option<f64>, is_whole: bool) {
    let id = c.input_named(name).unwrap().id;
    if let InputKind::Value { limits, .. } = &mut c.input_mut(id).unwrap().kind {
        *limits = ValueLimits {
            min: lo,
            max: hi,
            whole: is_whole,
            ..Default::default()
        };
    }
}

fn vals(c: &Configuration, numbers: &[(&str, f64)], grade: Option<&str>) -> ConfigValues {
    let mut v = ConfigValues::default();
    for (n, x) in numbers {
        v.set(c.input_named(n).unwrap().id, InputValue::Number(*x));
    }
    if let Some(g) = grade {
        let i = c.input_named("Grade").unwrap();
        let InputKind::List { rows, .. } = &i.kind else {
            unreachable!()
        };
        let row = rows.iter().find(|r| r.name == g).unwrap().id;
        v.set(i.id, InputValue::Row(row));
    }
    v
}

fn access(c: &mut Configuration, name: &str, a: Access) {
    let id = c.input_named(name).unwrap().id;
    c.input_mut(id).unwrap().access = a;
}

#[test]
fn a_preset_is_picked_then_modified_then_reset() {
    let mut d = Doc::new();
    // Without a default preset an instance starts from the inputs' defaults, whatever the
    // studio shows.
    let thick = d.preset("Thick");
    let ConfigChange::Preset(thick_id) = thick else {
        unreachable!()
    };
    let element = d.el;
    d.run(&ShowPreset {
        element,
        preset: thick_id,
    });
    assert_eq!(d.cfg().shown_preset().unwrap().0.name, "Thick");
    let i = d.insert(None);
    assert_eq!(d.thick(i), 10.0);
    assert_eq!(d.shown(i), None);

    d.run(&d.change(i, vec![thick.clone()]));
    assert_eq!(d.thick(i), 20.0);
    assert_eq!(d.shown(i), Some(("Thick".into(), false)));

    d.run(&d.change(i, vec![d.set("Thick", 30.0)]));
    assert_eq!(d.thick(i), 30.0);
    assert_eq!(d.shown(i), Some(("Thick".into(), true)));
    // Put back by hand: the preset as it is again.
    d.run(&d.change(i, vec![d.set("Thick", 20.0)]));
    assert_eq!(d.shown(i), Some(("Thick".into(), false)));

    // With a default preset, a new instance and Reset start from it.
    d.edit(|c| c.default_preset = Some(thick_id)).unwrap();
    let j = d.insert(None);
    assert_eq!(d.thick(j), 20.0);
    d.run(&d.change(j, vec![d.set("Thick", 7.0)]));
    d.run(&d.change(j, vec![ConfigChange::Reset]));
    assert_eq!(d.shown(j), Some(("Thick".into(), false)));
}

#[test]
fn unmodified_instances_follow_their_preset() {
    let mut d = Doc::new();
    let (a, b) = (d.insert(None), d.insert(None));
    d.run(&d.change(a, vec![d.preset("Thick")]));
    d.run(&d.change(b, vec![d.preset("Thick"), d.set("Count", 6.0)]));
    let v = vals(d.cfg(), &[("Thick", 25.0), ("Count", 8.0)], Some("High"));
    d.edit(|c| c.presets[1].values = v).unwrap();
    assert_eq!((d.thick(a), d.thick(b)), (25.0, 20.0));
    d.h.undo(&mut d.d).unwrap();
    assert_eq!((d.thick(a), d.thick(b)), (20.0, 20.0));
    d.h.redo(&mut d.d).unwrap();
    assert_eq!(d.thick(a), 25.0);

    // Deleted: its values stay. Undone: it follows again.
    d.edit(|c| drop(c.presets.remove(1))).unwrap();
    assert_eq!(d.thick(a), 25.0);
    assert_eq!(d.shown(a), None);
    d.h.undo(&mut d.d).unwrap();
    assert_eq!(d.shown(a), Some(("Thick".into(), false)));

    // Saved and read back.
    let text = ron::to_string(&d.d).unwrap();
    assert_eq!(ron::from_str::<Document>(&text).unwrap(), d.d);
}

#[test]
fn access_holds_those_who_use_it_not_the_author() {
    let mut d = Doc::new();
    let i = d.insert(None);
    d.run(&d.change(i, vec![d.set("Count", 6.0)]));
    d.edit(|c| {
        access(c, "Count", Access::Private);
        access(c, "Grade", Access::ReadOnly);
        access(c, "Thick", Access::Document);
    })
    .unwrap();
    // What it had set is the author's now, and changing another input keeps it so.
    let count = d.cfg().input_named("Count").unwrap().id;
    let has = |d: &Doc| {
        let c = d.of(i).configuration.as_ref().unwrap();
        c.values.get(count).cloned()
    };
    d.run(&d.change(i, vec![d.set("Thick", 12.0)]));
    assert_eq!(has(&d), Some(InputValue::Number(4.0)));
    let set = d.change(i, vec![d.set("Count", 5.0)]);
    let e = d.refused(&set);
    assert!(e.contains("can't be set from outside"), "{e}");
    // A preset sets it.
    d.run(&d.change(i, vec![d.preset("Thick")]));
    assert_eq!(has(&d), Some(InputValue::Number(8.0)));

    // Not by another way either.
    let v = vals(d.cfg(), &[("Count", 11.0)], None);
    let (assembly, studio) = (d.asm, d.el);
    d.refused(&SetInstanceConfiguration {
        assembly,
        instances: vec![i],
        values: Some(v.clone()),
    });
    let bad = d.instance(Some(InstanceConfiguration::new(studio, v.clone())));
    d.refused(&InsertInstance {
        element: assembly,
        instance: bad,
    });
    // A copy of an instance keeps what it has.
    let same = d.of(i).configuration.clone();
    d.insert(same);

    // The BOM's line leaves the private one out.
    let copy = d.of(i).source.element();
    let line = cadrs_core::configuration::describe_element(&d.d, copy);
    assert_eq!(line, "Thick 20 mm, High");
    // The author sets anything.
    d.run(&cadrs_core::configuration::SetActiveConfiguration {
        element: studio,
        values: v,
    });
}

#[test]
fn presets_only_takes_presets_alone() {
    let mut d = Doc::new();
    let e = d.edit(|c| {
        c.presets.clear();
        c.offer = Offer::PresetsOnly;
    });
    assert!(e.unwrap_err().contains("needs a preset"));

    let i = d.insert(None);
    // With no default, a new use starts from the first preset.
    let mut c = d.cfg().clone();
    c.offer = Offer::PresetsOnly;
    assert_eq!(c.default_preset, None);
    assert_eq!(c.starting().preset.map(|p| p.id), Some(c.presets[0].id));
    d.edit(|c| {
        c.offer = Offer::PresetsOnly;
        c.default_preset = Some(c.presets[0].id);
    })
    .unwrap();
    // (Placed before: kept.)
    assert_eq!(d.thick(i), 10.0);
    let set = d.change(i, vec![d.set("Thick", 12.0)]);
    let e = d.refused(&set);
    assert!(e.contains("only its presets"), "{e}");
    d.run(&d.change(i, vec![d.preset("Thick")]));
    assert_eq!(d.thick(i), 20.0);
    let j = d.insert(None);
    assert_eq!(d.thick(j), 5.0);
    let studio = d.el;
    let save = EditOwnPreset {
        studio,
        edit: OwnPresetEdit::Save(Preset::new("Mine", ConfigValues::default())),
    };
    d.refused(&save);

    // Values only: its presets aren't offered.
    let thick = d.preset("Thick");
    d.edit(|c| c.offer = Offer::ValuesOnly).unwrap();
    let pick = d.change(j, vec![thick]);
    d.refused(&pick);
    d.run(&d.change(j, vec![d.set("Thick", 12.0)]));
}

#[test]
fn own_presets_stay_out_of_the_studio() {
    let mut d = Doc::new();
    let studio = d.el;
    let before = d.d.element(studio).unwrap().clone();
    let mut mine = Preset::new(" Mine ", vals(d.cfg(), &[("Thick", 15.0)], None));
    let id = mine.id;
    let save = |p: &Preset| EditOwnPreset {
        studio,
        edit: OwnPresetEdit::Save(p.clone()),
    };
    d.run(&save(&mine));
    assert_eq!(*d.d.element(studio).unwrap(), before);
    let i = d.insert(None);
    d.run(&d.change(i, vec![ConfigChange::Preset(id)]));
    assert_eq!(d.thick(i), 15.0);
    assert_eq!(d.shown(i), Some(("Mine".into(), false)));
    // Edited, it is followed as the author's are.
    mine.values = vals(d.cfg(), &[("Thick", 16.0)], None);
    d.run(&save(&mine));
    assert_eq!(d.thick(i), 16.0);
    // A name taken, in any case; a value outside the limits.
    d.refused(&save(&Preset::new("thin", ConfigValues::default())));
    let wide = vals(d.cfg(), &[("Thick", 99.0)], None);
    d.refused(&save(&Preset::new("Wide", wide)));

    // The author's limits don't answer to it, and it is then no longer picked.
    d.run(&d.change(i, vec![d.set("Thick", 3.0)]));
    d.edit(|c| {
        limits(c, "Thick", None, Some(20.0), false);
        let id = c.input_named("Thick").unwrap().id;
        if let InputKind::Value { limits, .. } = &mut c.input_mut(id).unwrap().kind {
            limits.allowed = vec![3.0, 5.0, 10.0, 20.0];
        }
    })
    .unwrap();
    let pick = d.change(i, vec![ConfigChange::Preset(id)]);
    let e = d.refused(&pick);
    assert!(e.contains("Mine") && e.contains("allowed"), "{e}");

    d.run(&EditOwnPreset {
        studio,
        edit: OwnPresetEdit::Delete(id),
    });
    assert!(d.d.own_presets.is_empty());
    d.edit(|c| c.no_own_presets = true).unwrap();
    d.refused(&save(&Preset::new("More", ConfigValues::default())));
}

#[test]
fn a_preset_is_held_to_the_limits() {
    let mut d = Doc::new();
    // Limits a preset breaks are refused, naming it.
    let e = d
        .edit(|c| limits(c, "Thick", None, Some(15.0), false))
        .unwrap_err();
    assert!(e.contains("preset Thick") && e.contains("20 mm"), "{e}");
    // So is a deleted row it picks.
    let e = d
        .edit(|c| {
            let id = c.input_named("Grade").unwrap().id;
            if let InputKind::List { rows, .. } = &mut c.input_mut(id).unwrap().kind {
                rows.pop();
            }
        })
        .unwrap_err();
    assert!(e.contains("preset Thick"), "{e}");
    let e = d.edit(|c| c.presets[1].name = "THIN".into()).unwrap_err();
    assert!(e.contains("two presets"), "{e}");
    // The limits and the preset moved together, with an instance on it.
    let i = d.insert(None);
    d.run(&d.change(i, vec![d.preset("Thick")]));
    let count = d.cfg().input_named("Thick").unwrap().id;
    d.edit(|c| {
        limits(c, "Thick", None, Some(15.0), false);
        c.presets[1].values.set(count, InputValue::Number(15.0));
    })
    .unwrap();
    assert_eq!(d.thick(i), 15.0);

    // An input added later takes its default; one removed leaves the presets.
    d.edit(|c| c.inputs.push(ConfigInput::checkbox("Turbo", true)))
        .unwrap();
    d.run(&d.change(i, vec![d.preset("Thick")]));
    d.edit(|c| c.inputs.retain(|i| i.name != "Count")).unwrap();
    assert_eq!(d.cfg().presets[0].values.0.len(), 1);
}

#[test]
fn whole_numbers_units_and_rounded_limits() {
    let mut d = Doc::new();
    let i = d.insert(None);
    let set = d.change(i, vec![d.set("Count", 4.5)]);
    let e = d.refused(&set);
    assert!(e.contains("not a whole number"), "{e}");

    let mut size = ConfigInput::value("Displacement", ValueKind::Number, 500.0);
    size.unit = "cc".into();
    let mm = Units::default();
    assert_eq!(size.show(500.0, Some(&mm)), "500 cc");
    for t in ["550 cc", "550cc", " 550 "] {
        assert_eq!(size.parse(t, &mm), Ok(550.0));
    }
    assert!(size.parse("550 mm", &mm).is_err());

    // A 150 mm limit typed back as an inch document shows it is that limit, not refused.
    let inch = Units {
        length: LengthUnit::Inch,
        ..Default::default()
    };
    let mut len = ConfigInput::value("Length", ValueKind::Length, 200.0);
    if let InputKind::Value { limits, .. } = &mut len.kind {
        limits.min = Some(150.0);
    }
    let shown = len.show(150.0, Some(&inch));
    let typed = len.parse(&shown, &inch).unwrap();
    assert_eq!(
        len.admit(&InputValue::Number(typed), &inch),
        Ok(InputValue::Number(150.0))
    );
    let e = len.admit(&InputValue::Number(25.4), &inch).unwrap_err();
    assert!(e.contains("1 in is below the minimum, 5.90551 in"), "{e}");

    let near = |l: ValueLimits, x| l.nearest(x);
    let whole = ValueLimits {
        min: Some(1.5),
        max: Some(6.5),
        whole: true,
        allowed: vec![],
    };
    assert_eq!(near(whole.clone(), 0.0), 2.0);
    assert_eq!(near(whole, 9.0), 6.0);
    let two = ValueLimits {
        allowed: vec![10.0, 10.0],
        ..Default::default()
    };
    assert!(two.problem(&|x| x.to_string()).unwrap().contains("twice"));
}

/// A document without any of it is saved as it was before presets.
#[test]
fn nothing_new_is_saved_unless_used() {
    let mut c = Configuration::default();
    c.inputs
        .push(ConfigInput::value("Length", ValueKind::Length, 5.0));
    let text = ron::to_string(&c).unwrap();
    for word in ["preset", "offer", "access", "unit", "description", "limits"] {
        assert!(!text.contains(word), "{word} in {text}");
    }
}

/// What an instance shows as its preset is what it follows: the defaults saved as a preset are
/// that preset for a new instance, and one placed before it, or while presets aren't offered,
/// isn't moved by it.
#[test]
fn a_preset_shown_is_followed() {
    let mut d = Doc::new();
    d.edit(|c| c.presets.clear()).unwrap();
    let before = d.insert(None);
    d.edit(|c| c.presets.push(Preset::new("Standard", c.defaults())))
        .unwrap();
    let after = d.insert(None);
    let shown = |d: &Doc, i| {
        let c = d.of(i).configuration.clone().unwrap().choice();
        d.cfg().preset_of(&[], &c).map(|(p, m)| (p.name.clone(), m))
    };
    assert_eq!(shown(&d, before), None);
    assert_eq!(shown(&d, after), Some(("Standard".into(), false)));
    let thick = |d: &mut Doc, x: f64| {
        let v = vals(d.cfg(), &[("Thick", x)], None);
        d.edit(|c| c.presets[0].values = c.complete(&v)).unwrap();
    };
    thick(&mut d, 15.0);
    assert_eq!((d.thick(before), d.thick(after)), (10.0, 15.0));
    d.edit(|c| c.offer = Offer::ValuesOnly).unwrap();
    thick(&mut d, 33.0);
    assert_eq!(d.thick(after), 15.0);
    // Typing a preset's very values picks it.
    d.edit(|c| c.offer = Offer::default()).unwrap();
    d.run(&d.change(before, vec![d.set("Thick", 33.0)]));
    assert_eq!(shown(&d, before), Some(("Standard".into(), false)));
}

/// An input closed to those who use the studio is its author's on instances placed before too,
/// beside values of their own; undone, each has its own again.
#[test]
fn a_closed_input_is_the_authors() {
    let mut d = Doc::new();
    let i = d.insert(None);
    d.run(&d.change(i, vec![d.set("Count", 4.0), d.set("Thick", 12.0)]));
    let count = |d: &Doc| {
        let id = d.cfg().input_named("Count").unwrap().id;
        d.of(i)
            .configuration
            .as_ref()
            .unwrap()
            .values
            .get(id)
            .cloned()
    };
    let close = |c: &mut Configuration, x: f64| {
        access(c, "Count", Access::ReadOnly);
        let n = c.inputs.iter_mut().find(|i| i.name == "Count").unwrap();
        if let InputKind::Value { default, .. } = &mut n.kind {
            *default = x;
        }
    };
    d.edit(|c| close(c, 6.0)).unwrap();
    assert_eq!(count(&d), Some(InputValue::Number(6.0)));
    assert_eq!(d.thick(i), 12.0);
    d.edit(|c| close(c, 7.0)).unwrap();
    assert_eq!(count(&d), Some(InputValue::Number(7.0)));
    d.h.undo(&mut d.d);
    assert_eq!(count(&d), Some(InputValue::Number(6.0)));
    d.h.undo(&mut d.d);
    assert_eq!(count(&d), Some(InputValue::Number(4.0)));
    d.h.redo(&mut d.d);
    assert_eq!(count(&d), Some(InputValue::Number(6.0)));
}

/// An input an assembly sets by an expression can't be closed under it.
#[test]
fn an_input_an_assembly_sets_stays_open() {
    let mut d = Doc::new();
    let i = d.insert(None);
    let id = d.cfg().input_named("Count").unwrap().id;
    let asm = d.asm;
    let a = d.d.element_mut(asm).unwrap().assembly_model_mut().unwrap();
    a.instance_mut(i).unwrap().configuration_exprs = vec![(id, "3".into())];
    let name = d.d.element(asm).unwrap().name.clone();
    let e = d.edit(|c| access(c, "Count", Access::Private)).unwrap_err();
    assert!(e.contains("Count is set by") && e.contains(&name), "{e}");
    d.edit(|c| access(c, "Thick", Access::Private)).unwrap();
}

/// With its preset deleted, or presets not offered any more, an instance keeps what it sets
/// itself and still takes the author's value of a closed input; undone, the preset's again.
#[test]
fn a_closed_input_follows_without_its_preset() {
    for delete in [true, false] {
        let mut d = Doc::new();
        let i = d.insert(None);
        d.run(&d.change(i, vec![d.preset("Thick")]));
        let count = |d: &Doc| {
            let id = d.cfg().input_named("Count").unwrap().id;
            d.of(i)
                .configuration
                .as_ref()
                .unwrap()
                .values
                .get(id)
                .cloned()
        };
        assert_eq!(count(&d), Some(InputValue::Number(8.0)));
        d.edit(|c| access(c, "Count", Access::Private)).unwrap();
        assert_eq!(count(&d), Some(InputValue::Number(8.0)));
        d.edit(|c| {
            if delete {
                c.presets.retain(|p| p.name != "Thick");
            } else {
                c.offer = Offer::ValuesOnly;
            }
        })
        .unwrap();
        assert_eq!(count(&d), Some(InputValue::Number(4.0)), "{delete}");
        assert_eq!(d.thick(i), 20.0);
        d.h.undo(&mut d.d);
        assert_eq!(count(&d), Some(InputValue::Number(8.0)));
    }
}

/// Replace instances brings a configured part as Insert does, and takes a configured one away.
#[test]
fn replacing_starts_from_the_authors_defaults() {
    use cadrs_core::assembly::{InstanceSource, replace::ReplaceInstances};
    let mut d = Doc::new();
    // A second studio like the first: another tab, its own configuration.
    let mut other = d.d.element(d.el).unwrap().clone();
    other.id = ElementId::new();
    other.name = "Other".into();
    let (a, b) = (d.el, other.id);
    d.d.elements.push(other);
    d.run(&cadrs_core::configuration::SetActiveConfiguration {
        element: b,
        values: vals(d.cfg(), &[("Thick", 37.0)], None),
    });
    let i = d.insert(None);
    d.run(&d.change(i, vec![d.set("Thick", 12.0)]));
    let to = |d: &Doc, element| ReplaceInstances {
        element: d.asm,
        instances: vec![i],
        source: InstanceSource::Part {
            element,
            part: PLATE_PART,
        },
        mates: vec![],
        dropped: vec![],
    };
    let cmd = to(&d, b);
    d.run(&cmd);
    let c = d.of(i).configuration.clone().unwrap();
    assert_eq!(c.studio, b);
    assert_eq!(d.thick(i), 10.0);
    // The part it is already: nothing changes, its values stay.
    d.run(&d.change(i, vec![d.set("Thick", 15.0)]));
    let cmd = to(&d, b);
    d.run(&cmd);
    assert_eq!(d.thick(i), 15.0);
    // By a part without a configuration: it has none.
    d.run(&EditConfiguration {
        element: a,
        configuration: Configuration::default(),
        label: "Edit".into(),
    });
    let cmd = to(&d, a);
    d.run(&cmd);
    assert_eq!(d.of(i).configuration, None);
    assert_eq!(d.of(i).source.element(), a);
}

/// Replace matches each mate with the part as it will be: one that is that part already keeps its
/// mate, another part of the same studio is matched in the configuration the instance has, and
/// one of another studio in its author's defaults.
#[test]
fn replacing_matches_the_mates_in_the_right_configuration() {
    use cadrs_core::assembly::connector::{
        ConnectorAnchor, EntityRef, MateConnector, implicit_points,
    };
    use cadrs_core::assembly::mate::{Mate, MateFeature, MateId, MateKind, MateType};
    use cadrs_core::assembly::replace::plan_replacing;
    use cadrs_core::ids::PartId;
    let mut d = Doc::new();
    let mut other = d.d.element(d.el).unwrap().clone();
    other.id = ElementId::new();
    let b = other.id;
    d.d.elements.push(other);
    let (i, ground) = (d.insert(None), d.insert(None));
    d.run(&d.change(i, vec![d.set("Thick", 20.0)]));
    let second = PartId::new(PLATE, 7);
    // (Each studio also has the plate as a second part.)
    let build = |d: &Doc, e: ElementId| {
        let mut b = (*rebuild::build(&d.d.element(e)?.active_features())).clone();
        let mut p = b.part(PLATE_PART)?.clone();
        p.id = second;
        b.parts.push(p);
        Some(std::sync::Arc::new(b))
    };
    // A mate on the top, 20 mm up.
    let solid = build(&d, d.of(i).source.element()).unwrap();
    let solid = solid.part(PLATE_PART).unwrap().solid.arc();
    let top = solid
        .faces
        .iter()
        .flat_map(|f| implicit_points(&solid, &EntityRef::Face(f.name)))
        .find(|p| (p.frame.origin[2].abs() - 20.0).abs() < 1e-6 && p.frame.z[2].abs() > 0.99)
        .expect("a point on the top");
    let on = |instance, anchor| MateConnector {
        instance,
        anchor,
        frame: top.frame,
        flip: false,
        reorient: 0,
        edit: Default::default(),
    };
    let mate = Mate::new(
        MateType::Fastened,
        on(
            i,
            ConnectorAnchor::Implicit {
                point: top.point,
                owner: top.owner,
            },
        ),
        on(ground, ConnectorAnchor::Frame),
    );
    let id = MateId::new();
    let element = d.asm;
    d.run(&cadrs_core::assembly::commands::AddMateFeature {
        element,
        feature: MateFeature::new(id, "Fastened 1", MateKind::Mate(mate)),
        poses: vec![],
    });
    let plan = |element, part| {
        let source = InstanceSource::Part { element, part };
        let (kept, dropped) = plan_replacing(&d.d, d.asm, &[i], source, |e| build(&d, e)).unwrap();
        (kept.len(), dropped)
    };
    assert_eq!(plan(d.el, PLATE_PART), (0, vec![]), "it is that part");
    assert_eq!(plan(d.el, second), (1, vec![]), "at 20 mm still");
    assert_eq!(plan(b, PLATE_PART), (0, vec![id]), "10 mm there");
    // A part that isn't in the configuration it would come in: no plan.
    let source = InstanceSource::Part {
        element: b,
        part: PartId::new(PLATE, 99),
    };
    assert!(plan_replacing(&d.d, d.asm, &[i], source, |e| build(&d, e)).is_none());
}

/// An instance of another document's part replaced by one of this document's: the link goes.
#[test]
fn replacing_a_linked_instance_drops_its_link() {
    use cadrs_core::assembly::replace::replaced;
    let d = Doc::new();
    let mut i = d.instance(None);
    i.link = Some(cadrs_core::external::SourceRef::version(
        Some(cadrs_core::ids::DocumentId::new()),
        ElementId::new(),
        cadrs_core::history_log::VersionId::new(),
    ));
    i.source = InstanceSource::Part {
        element: ElementId::new(),
        part: PLATE_PART,
    };
    let source = InstanceSource::Part {
        element: d.el,
        part: PLATE_PART,
    };
    let new = replaced(&d.d, &i, source).unwrap();
    assert_eq!(new.link, None);
    assert_eq!(new.configuration.unwrap().studio, d.el);
}

/// An instance placed before its studio had a configuration has none: any change gives it one,
/// also to what it shows already. One that has it is changed only by another value.
#[test]
fn an_instance_placed_before_gets_a_configuration() {
    let mut d = Doc::new();
    let element = d.el;
    d.run(&EditConfiguration {
        element,
        configuration: Configuration::default(),
        label: "Edit".into(),
    });
    let i = d.insert(None);
    d.run(&ExposeParameter {
        element,
        input: ConfigInputId::new(),
        target: ParamTarget::Field {
            feature: PLATE,
            label: "Depth".into(),
            occurrence: 0,
        },
        name: "Thick".into(),
    });
    d.edit(|c| limits(c, "Thick", Some(1.0), Some(40.0), false))
        .unwrap();
    assert_eq!(d.of(i).configuration, None);
    for value in [10.0, 20.0] {
        let cmd = d.change(i, vec![d.set("Thick", value)]);
        assert!(cmd.changes(&d.d), "{value}");
        d.run(&cmd);
        assert_eq!(d.thick(i), value);
        assert!(!cmd.changes(&d.d), "{value} again");
    }
    // Refused: run, so that it says why.
    assert!(d.change(i, vec![d.set("Thick", 99.0)]).changes(&d.d));
}
