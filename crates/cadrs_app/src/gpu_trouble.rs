//! Graphics trouble the person can do something about (issue #687), said in words and not as a
//! crash report. Both parts are for a person's runs only (those with a [`crate::crash::Session`]):
//! scenarios and headless runs draw in software on purpose and have nobody to tell.
//!
//! - A start on a software renderer (Windows' *Microsoft Basic Render Driver*, Mesa's llvmpipe:
//!   no driver for the graphics card was found) opens the *No graphics card driver* dialog:
//!   what cadrs is drawing with, that it is slow and can run out of memory, and what to do.
//! - A renderer that runs out of memory, or loses its device, ends in the system's message box
//!   and a normal close. Left alone it is a panic: wgpu hands back an invalid buffer or texture,
//!   Bevy only looks at the error at the next frame's extract, and the same frame panics on the
//!   first use of it (`Failed to get mapped range for buffer created with mapped_at_creation`).
//!   So the render schedule runs under [`guard`], which holds a panic until the next extract has
//!   told [`on_render_error`] of the error behind it; a panic with no such error goes on then.

use bevy::prelude::*;
use bevy::text::{FontWeight, Justify, LineBreak};
use bevy::ui_widgets::Activate;
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::prelude::*;
use cadrs_ui::{Button, Dialog, DialogClose};

pub struct GpuTroublePlugin;

impl Plugin for GpuTroublePlugin {
    fn build(&self, app: &mut App) {
        #[cfg(not(target_arch = "wasm32"))]
        if app.world().contains_resource::<crate::crash::Session>() {
            app.add_systems(Update, software_adapter_notice);
            guard::install(app);
        }
        let _ = app;
    }
}

#[derive(Component)]
struct SoftwareDialog;

/// Whether the adapter draws on the processor.
#[cfg(not(target_arch = "wasm32"))]
fn is_software(info: &wgpu::AdapterInfo) -> bool {
    info.device_type == wgpu::DeviceType::Cpu
}

/// Opens the dialog once the app can show one, on a start with a software renderer.
#[cfg(not(target_arch = "wasm32"))]
fn software_adapter_notice(
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    theme: Option<Res<Theme>>,
    mut done: Local<bool>,
    mut commands: Commands,
) {
    let (Some(adapter), Some(_)) = (adapter, theme) else {
        return;
    };
    if std::mem::replace(&mut *done, true) || !is_software(&adapter) {
        return;
    }
    warn!(
        "drawing in software ({}): no graphics card driver found",
        adapter.name
    );
    let name = adapter.name.clone();
    commands.queue(move |world: &mut World| open_software_dialog(world, &name));
}

/// Opens the *No graphics card driver* dialog, naming the software renderer `adapter`.
pub fn open_software_dialog(world: &mut World, adapter: &str) {
    if world
        .query_filtered::<(), With<SoftwareDialog>>()
        .iter(world)
        .next()
        .is_some()
    {
        return;
    }
    let theme = world.resource::<Theme>().clone();
    let (tb, tf) = (theme.clone(), theme.clone());
    let intro = tr_with("gpu-software-intro", &[("adapter", adapter)]);
    world.commands().spawn((
        Dialog::new("software-gpu-dialog")
            .title(tr("gpu-software-title"))
            .width(560.0)
            .body(move |b| {
                for (text, color) in [
                    (intro, tb.foreground),
                    (tr("gpu-software-fix"), tb.foreground),
                    (tr("gpu-software-remote"), tb.muted_foreground),
                ] {
                    b.spawn(tb.text(text, tb.font_base, FontWeight::NORMAL, color))
                        .insert(TextLayout::new(Justify::Left, LineBreak::WordBoundary));
                }
            })
            .footer(move |f| {
                f.spawn((
                    Button::new("software-gpu-ok")
                        .label(tr("common-ok"))
                        .primary()
                        .build(&tf),
                    observe(
                        |_: On<Activate>,
                         q: Query<Entity, With<SoftwareDialog>>,
                         mut commands: Commands| {
                            for e in &q {
                                commands.trigger(DialogClose { entity: e });
                            }
                        },
                    ),
                ));
            })
            .build(&theme),
        SoftwareDialog,
    ));
    world.flush();
}

#[cfg(not(target_arch = "wasm32"))]
mod guard {
    use std::any::Any;
    use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
    use std::sync::Mutex;

    use bevy::ecs::schedule::{InternedScheduleLabel, ScheduleLabel};
    use bevy::prelude::*;
    use bevy::render::RenderApp;
    use bevy::render::error_handler::{
        ErrorType, RenderError, RenderErrorHandler, RenderErrorPolicy,
    };
    use cadrs_ui::i18n::tr;

    /// The render app's update schedule: Bevy's own, run under `catch_unwind`.
    #[derive(ScheduleLabel, Debug, Hash, PartialEq, Eq, Clone)]
    struct GuardedRender;

    /// Bevy's update schedule of the render app.
    #[derive(Resource)]
    struct Inner(InternedScheduleLabel);

    /// A panic of the last render, held until the next extract has reported the renderer's
    /// errors.
    #[derive(Resource)]
    struct HeldPanic(Mutex<Box<dyn Any + Send>>);

    pub fn install(app: &mut App) {
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        let Some(inner) = render.update_schedule else {
            return;
        };
        render.insert_resource(Inner(inner));
        render.add_systems(GuardedRender, run_guarded);
        render.update_schedule = Some(GuardedRender.intern());
        if let Ok(how) = std::env::var("CADRS_CRASH")
            && matches!(how.as_str(), "gpu-memory" | "render-panic")
        {
            render.add_systems(bevy::render::Render, provoke(how == "gpu-memory"));
        }
        app.insert_resource(RenderErrorHandler(on_render_error));
    }

    /// `CADRS_CRASH=gpu-memory|render-panic` (`crate::debug_tools`): 120 frames in, a panic in
    /// the render schedule, for `gpu-memory` after a texture no machine has the memory for.
    fn provoke(
        out_of_memory: bool,
    ) -> impl FnMut(Local<u32>, Res<bevy::render::renderer::RenderDevice>) {
        use bevy::render::render_resource::{
            Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages,
        };
        move |mut frames, device| {
            *frames += 1;
            if *frames != 120 {
                return;
            }
            if out_of_memory {
                // 2048³ texels of 16 bytes: 137 GB.
                let _ = device.create_texture(&TextureDescriptor {
                    label: Some("CADRS_CRASH"),
                    size: Extent3d {
                        width: 2048,
                        height: 2048,
                        depth_or_array_layers: 2048,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D3,
                    format: TextureFormat::Rgba32Float,
                    usage: TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
            }
            panic!("CADRS_CRASH: a panic in the render schedule");
        }
    }

    fn run_guarded(world: &mut World) {
        if let Some(held) = world.remove_resource::<HeldPanic>() {
            // No renderer error explained it: it is a bug, and goes on as one.
            resume_unwind(held.0.into_inner().unwrap_or_else(|e| e.into_inner()));
        }
        let inner = world.resource::<Inner>().0;
        if let Err(panic) = catch_unwind(AssertUnwindSafe(|| {
            let _ = world.try_run_schedule(inner);
        })) {
            world.insert_resource(HeldPanic(Mutex::new(panic)));
        }
    }

    /// What to tell the person about a renderer error, if it is one of theirs to solve.
    pub(super) fn explanation(ty: ErrorType) -> Option<&'static str> {
        match ty {
            ErrorType::OutOfMemory => Some("gpu-out-of-memory"),
            ErrorType::DeviceLost => Some("gpu-device-lost"),
            _ => None,
        }
    }

    /// Bevy's handler of renderer errors (called at extract, on the main thread). Out of memory
    /// and a lost device are told in the system's message box, as the app can draw none of its
    /// own any more, and close the app; any other error quits as Bevy's default does, and a held
    /// panic stays to be reported.
    fn on_render_error(
        error: &RenderError,
        main_world: &mut World,
        render_world: &mut World,
    ) -> RenderErrorPolicy {
        let Some(key) = explanation(error.ty) else {
            error!("quitting: renderer error {:?}", error.ty);
            main_world.write_message(AppExit::error());
            return RenderErrorPolicy::StopRendering;
        };
        render_world.remove_resource::<HeldPanic>();
        error!(
            "closing: renderer error {:?} {}",
            error.ty, error.description
        );
        cadrs_core::history_log::flush_saves();
        cadrs_ui::message_box::error(
            &tr("gpu-failed-title"),
            &format!("{}\n\n{}", tr(key), tr("gpu-failed-saved")),
        );
        // Not through `AppExit`: the render world lost its schedules to the panic, and the rest
        // of this frame would panic on them.
        crate::crash::clean_exit();
        std::process::exit(1);
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[derive(ScheduleLabel, Debug, Hash, PartialEq, Eq, Clone)]
        struct Fake;

        #[derive(Resource)]
        struct Panics(bool);

        fn world() -> World {
            let mut world = World::new();
            world.insert_resource(Inner(Fake.intern()));
            let mut inner = Schedule::new(Fake);
            inner.add_systems(|p: Res<Panics>| assert!(!p.0, "render panic"));
            world.add_schedule(inner);
            let mut guarded = Schedule::new(GuardedRender);
            guarded.add_systems(run_guarded);
            world.add_schedule(guarded);
            world
        }

        #[test]
        fn a_render_panic_is_held_one_frame() {
            let mut world = world();
            world.insert_resource(Panics(false));
            world.run_schedule(GuardedRender);
            assert!(!world.contains_resource::<HeldPanic>());

            world.insert_resource(Panics(true));
            world.run_schedule(GuardedRender);
            assert!(world.contains_resource::<HeldPanic>());

            // Nothing explained it by the next frame: it goes on.
            let next = catch_unwind(AssertUnwindSafe(|| world.run_schedule(GuardedRender)));
            let message = next.unwrap_err();
            let message = message
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| message.downcast_ref::<&str>().copied())
                .unwrap_or_default();
            assert!(message.contains("render panic"), "{message}");
        }

        #[test]
        fn an_explained_panic_is_dropped() {
            let mut world = world();
            world.insert_resource(Panics(true));
            world.run_schedule(GuardedRender);
            // What `on_render_error` does for out of memory.
            world.remove_resource::<HeldPanic>();
            world.insert_resource(Panics(false));
            world.run_schedule(GuardedRender);
            assert!(!world.contains_resource::<HeldPanic>());
        }

        #[test]
        fn only_memory_and_device_loss_are_the_persons() {
            assert!(explanation(ErrorType::OutOfMemory).is_some());
            assert!(explanation(ErrorType::DeviceLost).is_some());
            assert!(explanation(ErrorType::Validation).is_none());
            assert!(explanation(ErrorType::Internal).is_none());
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn a_processor_adapter_is_software() {
        let mut info = wgpu::AdapterInfo::new(wgpu::DeviceType::Cpu, wgpu::Backend::Dx12);
        assert!(is_software(&info));
        info.device_type = wgpu::DeviceType::IntegratedGpu;
        assert!(!is_software(&info));
    }
}
