mod gestures;
mod overlay;
mod render;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_app_core::AppEffect;
use gtk4::{gdk, glib, prelude::*};

use crate::color_mgmt::detect_display_color_state;
use crate::renderer::{
    load_gl_context_for_gtk, ActiveViewportRenderer, GlDarkroomRenderer, RendererChoice,
    WgpuLinuxPresenter,
};
use crate::state::DarkroomAppState;

/// Callback hooks notified when viewport interactions commit edits or change zoom.
pub type ViewportChangeCallback = Rc<dyn Fn(Vec<AppEffect>)>;

/// Manages `viewport_stack` (`wgpu` DMA-BUF/Memory `GtkPicture` + `GtkGLArea` fallback),
/// stationary `GtkDrawingArea` crop overlay (`can-target = false`), and canvas-wide gestures.
pub struct ViewportWidget {
    canvas_overlay: gtk4::Overlay,
    viewport_stack: gtk4::Stack,
    wgpu_picture: gtk4::Picture,
    gl_area: gtk4::GLArea,
    crop_overlay: gtk4::DrawingArea,
    render_scheduled: Rc<Cell<bool>>,
    state: Rc<RefCell<DarkroomAppState>>,
}

impl ViewportWidget {
    pub fn connect(
        canvas_overlay: gtk4::Overlay,
        viewport_stack: gtk4::Stack,
        wgpu_picture: gtk4::Picture,
        gl_area: gtk4::GLArea,
        crop_overlay: gtk4::DrawingArea,
        state: Rc<RefCell<DarkroomAppState>>,
        on_commit: ViewportChangeCallback,
        on_status_refresh: Rc<dyn Fn()>,
    ) -> Self {
        gl_area.set_allowed_apis(gdk::GLAPI::GLES | gdk::GLAPI::GL);
        crop_overlay.set_can_target(false);

        let choice = RendererChoice::from_env();
        let initial_page = match choice {
            RendererChoice::Gl => "gl",
            RendererChoice::Auto | RendererChoice::Wgpu => "wgpu",
        };
        viewport_stack.set_visible_child_name(initial_page);

        let render_scheduled = Rc::new(Cell::new(false));
        Self::wire_wgpu_lifecycle(
            &wgpu_picture,
            &viewport_stack,
            &crop_overlay,
            choice,
            &render_scheduled,
            &state,
            &on_status_refresh,
        );
        Self::wire_gl_lifecycle(&gl_area, &viewport_stack, &state, &on_status_refresh);
        overlay::wire_crop_overlay(&crop_overlay, &canvas_overlay, &state);
        gestures::wire_gestures(
            &canvas_overlay,
            &viewport_stack,
            &wgpu_picture,
            &gl_area,
            &crop_overlay,
            &render_scheduled,
            &state,
            &on_commit,
            &on_status_refresh,
        );

        Self {
            canvas_overlay,
            viewport_stack,
            wgpu_picture,
            gl_area,
            crop_overlay,
            render_scheduled,
            state,
        }
    }

    pub fn queue_redraw(&self) {
        self.crop_overlay.queue_draw();
        if self.viewport_stack.visible_child_name().as_deref() == Some("wgpu") {
            schedule_wgpu_render(&self.wgpu_picture, &self.render_scheduled, &self.state);
        } else {
            self.gl_area.queue_render();
        }
    }

    pub fn load_photo_into_gpu(&self) {
        self.state.borrow_mut().pending_gpu_upload = true;
        self.queue_redraw();
    }

    pub fn canvas_overlay(&self) -> &gtk4::Overlay {
        &self.canvas_overlay
    }

    fn wire_wgpu_lifecycle(
        wgpu_picture: &gtk4::Picture,
        viewport_stack: &gtk4::Stack,
        crop_overlay: &gtk4::DrawingArea,
        choice: RendererChoice,
        render_scheduled: &Rc<Cell<bool>>,
        state: &Rc<RefCell<DarkroomAppState>>,
        on_status_refresh: &Rc<dyn Fn()>,
    ) {
        let state_realize = Rc::clone(state);
        let stack_weak = viewport_stack.downgrade();
        let sched_realize = Rc::clone(render_scheduled);
        let refresh_realize = Rc::clone(on_status_refresh);
        wgpu_picture.connect_realize(move |pic| {
            let is_wgpu_page = stack_weak
                .upgrade()
                .is_some_and(|s| s.visible_child_name().as_deref() == Some("wgpu"));
            if !is_wgpu_page {
                return;
            }
            match WgpuLinuxPresenter::new_default() {
                Ok(mut presenter) => {
                    let color_state = detect_display_color_state(pic);
                    if let Some(lut) = &color_state.display_icc_lut {
                        if let Err(err) =
                            presenter.upload_display_icc_lut(lut.size, &lut.data_rgba32f)
                        {
                            eprintln!("firstproof-linux: display ICC LUT upload error: {err}");
                        }
                    }
                    {
                        let mut st = state_realize.borrow_mut();
                        st.host
                            .set_display_color_info(color_state.display_color_info.clone());
                        st.color_state = color_state;
                        st.renderer = Some(ActiveViewportRenderer::Wgpu(Box::new(presenter)));
                        st.last_uploaded_curves = None;
                        st.last_uploaded_lut = None;
                        st.last_uploaded_proof_key = None;
                        st.pending_gpu_upload = true;
                    }
                    refresh_realize();
                    schedule_wgpu_render(pic, &sched_realize, &state_realize);
                }
                Err(err) => {
                    if choice == RendererChoice::Auto {
                        eprintln!(
                            "firstproof-linux: wgpu initialization failed ({err}); falling back to GL"
                        );
                        if let Some(stack) = stack_weak.upgrade() {
                            stack.set_visible_child_name("gl");
                        }
                    } else {
                        eprintln!("firstproof-linux: wgpu initialization error: {err}");
                    }
                }
            }
        });

        let state_unrealize = Rc::clone(state);
        wgpu_picture.connect_unrealize(move |pic| {
            // Release paintable before destroying the Vulkan device so any DMA-BUF texture drops first.
            pic.set_paintable(gdk::Paintable::NONE);
            let mut st = state_unrealize.borrow_mut();
            if matches!(st.renderer, Some(ActiveViewportRenderer::Wgpu(_))) {
                if let Some(mut renderer) = st.renderer.take() {
                    renderer.destroy();
                }
            }
        });

        // Re-render whenever canvas_overlay allocates/resizes (crop_overlay mirrors exact bounds).
        let pic_resize = wgpu_picture.downgrade();
        let stack_resize = viewport_stack.downgrade();
        let sched_resize = Rc::clone(render_scheduled);
        let state_resize = Rc::clone(state);
        let refresh_resize = Rc::clone(on_status_refresh);
        crop_overlay.connect_resize(move |_ov, w, h| {
            if w <= 1 || h <= 1 {
                return;
            }
            let is_wgpu = stack_resize
                .upgrade()
                .is_some_and(|s| s.visible_child_name().as_deref() == Some("wgpu"));
            if !is_wgpu {
                return;
            }
            if let Some(pic) = pic_resize.upgrade() {
                schedule_wgpu_render(&pic, &sched_resize, &state_resize);
            }
            refresh_resize();
        });

        // Re-render when switching back into Detail view while already allocated.
        let stack_map = viewport_stack.downgrade();
        let sched_map = Rc::clone(render_scheduled);
        let state_map = Rc::clone(state);
        wgpu_picture.connect_map(move |pic| {
            let is_wgpu = stack_map
                .upgrade()
                .is_some_and(|s| s.visible_child_name().as_deref() == Some("wgpu"));
            if is_wgpu {
                schedule_wgpu_render(pic, &sched_map, &state_map);
            }
        });

        // Re-render at new physical backing size when moving across HiDPI monitors.
        let stack_sf = viewport_stack.downgrade();
        let sched_sf = Rc::clone(render_scheduled);
        let state_sf = Rc::clone(state);
        wgpu_picture.connect_notify_local(Some("scale-factor"), move |pic, _pspec| {
            let is_wgpu = stack_sf
                .upgrade()
                .is_some_and(|s| s.visible_child_name().as_deref() == Some("wgpu"));
            if is_wgpu {
                schedule_wgpu_render(pic, &sched_sf, &state_sf);
            }
        });
    }

    fn wire_gl_lifecycle(
        gl_area: &gtk4::GLArea,
        viewport_stack: &gtk4::Stack,
        state: &Rc<RefCell<DarkroomAppState>>,
        on_status_refresh: &Rc<dyn Fn()>,
    ) {
        let state_realize = Rc::clone(state);
        let stack_weak = viewport_stack.downgrade();
        let refresh_realize = Rc::clone(on_status_refresh);
        gl_area.connect_realize(move |area| {
            let is_gl_page = stack_weak
                .upgrade()
                .is_some_and(|s| s.visible_child_name().as_deref() == Some("gl"));
            if !is_gl_page {
                return;
            }
            area.make_current();
            if area.error().is_some() {
                return;
            }
            let gl = match load_gl_context_for_gtk() {
                Ok(ctx) => ctx,
                Err(err) => {
                    eprintln!("firstproof-linux GL loader error: {err}");
                    return;
                }
            };
            let mut renderer = match unsafe { GlDarkroomRenderer::new(gl) } {
                Ok(r) => r,
                Err(err) => {
                    eprintln!("firstproof-linux GL init error: {err}");
                    return;
                }
            };
            let color_state = detect_display_color_state(area);
            if let Some(lut) = &color_state.display_icc_lut {
                renderer.upload_display_icc_lut(lut.size, &lut.data_rgba32f);
            }
            {
                let mut st = state_realize.borrow_mut();
                st.host
                    .set_display_color_info(color_state.display_color_info.clone());
                st.color_state = color_state;
                st.renderer = Some(ActiveViewportRenderer::Gl(Box::new(renderer)));
                st.last_uploaded_curves = None;
                st.last_uploaded_lut = None;
                st.last_uploaded_proof_key = None;
                st.pending_gpu_upload = true;
            }
            refresh_realize();
        });

        let state_resize = Rc::clone(state);
        let refresh_resize = Rc::clone(on_status_refresh);
        gl_area.connect_resize(move |_area, w, h| {
            {
                let mut st = state_resize.borrow_mut();
                st.phys_width = w.max(1);
                st.phys_height = h.max(1);
            }
            refresh_resize();
        });

        let state_render = Rc::clone(state);
        gl_area.connect_render(move |area, _gl_ctx| {
            let logical_w = area.width().max(1) as f64;
            let logical_h = area.height().max(1) as f64;
            let mut st = state_render.borrow_mut();
            let Some(prepared) = render::prepare_frame_and_uniforms(&mut st, logical_w, logical_h)
            else {
                return glib::Propagation::Stop;
            };
            let phys_w = st.phys_width.max(area.width() * area.scale_factor()).max(1);
            let phys_h = st.phys_height.max(area.height() * area.scale_factor()).max(1);
            if let Some(ActiveViewportRenderer::Gl(ref r)) = st.renderer {
                r.render(phys_w, phys_h, &prepared.uniforms, &prepared.geom);
            }
            glib::Propagation::Stop
        });

        let state_unrealize = Rc::clone(state);
        gl_area.connect_unrealize(move |area| {
            let is_gl = matches!(
                state_unrealize.borrow().renderer,
                Some(ActiveViewportRenderer::Gl(_))
            );
            if is_gl {
                area.make_current();
                if let Some(mut renderer) = state_unrealize.borrow_mut().renderer.take() {
                    renderer.destroy();
                }
            }
        });
    }
}

pub(super) fn schedule_wgpu_render(
    picture: &gtk4::Picture,
    render_scheduled: &Rc<Cell<bool>>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    if render_scheduled.replace(true) {
        return;
    }
    let sched = Rc::clone(render_scheduled);
    let st_rc = Rc::clone(state);
    picture.add_tick_callback(move |pic, _frame_clock| {
        sched.set(false);
        let logical_w = pic.width();
        let logical_h = pic.height();
        let surface_scale = pic
            .native()
            .and_then(|n| n.surface())
            .map(|s| s.scale())
            .unwrap_or_else(|| pic.scale_factor().max(1) as f64);
        let Some((phys_w, phys_h)) =
            render::compute_physical_size(logical_w, logical_h, surface_scale)
        else {
            // Skip rendering while unallocated so we never paint a 1x1 flat-color placeholder
            // or consume pending_gpu_upload before resize/map triggers the real frame.
            return glib::ControlFlow::Break;
        };
        let display = pic.display();

        // Render and drop the RefCell borrow BEFORE mutating GTK via `pic.set_paintable`.
        let rendered_texture = {
            let mut st = st_rc.borrow_mut();
            let Some(prepared) =
                render::prepare_frame_and_uniforms(&mut st, logical_w as f64, logical_h as f64)
            else {
                return glib::ControlFlow::Break;
            };
            st.phys_width = phys_w as i32;
            st.phys_height = phys_h as i32;
            if let Some(ActiveViewportRenderer::Wgpu(ref mut presenter)) = st.renderer {
                match presenter.render_to_gdk_texture(
                    &display,
                    phys_w,
                    phys_h,
                    prepared.color_mode,
                    &prepared.uniforms,
                    &prepared.geom,
                ) {
                    Ok(tex) => Some(tex),
                    Err(err) => {
                        eprintln!("firstproof-linux: wgpu render error: {err}");
                        None
                    }
                }
            } else {
                None
            }
        };

        if let Some(tex) = rendered_texture {
            pic.set_paintable(Some(&tex));
        }
        glib::ControlFlow::Break
    });
}

pub use firstproof_app_core::effective_display_dimensions;
