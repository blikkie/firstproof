use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use super::actions::{refresh_chrome, UiHandles};
use crate::dialogs::spawn_cancellable_worker;
use crate::io::decode_raw_stage2b_f16;
use crate::state::DarkroomAppState;

/// Refines an active RAW Detail preview in the background using Stage 2B full-resolution demosaic
/// (capped at 2560px longest edge) with bounded 3-entry LRU caching and generation stamping.
pub(crate) fn spawn_stage2b_refinement(
    photo_path: PathBuf,
    key_done: String,
    stage2b_req_id: u64,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let hw_2b = Rc::downgrade(handles);
    let st_chk = Rc::clone(state);
    let st_done = Rc::clone(state);

    spawn_cancellable_worker(
        move || st_chk.borrow().stage2b_request_id == stage2b_req_id,
        move || decode_raw_stage2b_f16(&photo_path, 2560),
        move |res| {
            let Some(h_2b) = hw_2b.upgrade() else {
                return;
            };
            let Ok((tw, th, pixels)) = res else {
                return;
            };
            let arc_pix = Arc::new(pixels);
            let new_subtitle = {
                let mut st = st_done.borrow_mut();
                st.stage2b_cache.retain(|(k, _, _, _)| k != &key_done);
                st.stage2b_cache
                    .push((key_done.clone(), tw, th, Arc::clone(&arc_pix)));
                while st.stage2b_cache.len() > 3 {
                    st.stage2b_cache.remove(0);
                }
                let is_still_active = st
                    .active_photo
                    .as_ref()
                    .is_some_and(|p| p.path.to_string_lossy() == key_done);
                if !is_still_active || st.stage2b_request_id != stage2b_req_id {
                    return;
                }
                let fname = if let Some(ref mut active) = st.active_photo {
                    active.width = tw;
                    active.height = th;
                    active.pixels = arc_pix;
                    Some(active.file_name.clone())
                } else {
                    None
                };
                if let Some(name) = fname {
                    st.stage2b_active_key = Some(key_done);
                    st.pending_gpu_upload = true;
                    Some(format!("{name} ({tw}×{th})"))
                } else {
                    None
                }
            };
            if let Some(sub) = new_subtitle {
                h_2b.window_title.set_subtitle(&sub);
                h_2b.viewport.queue_redraw();
                refresh_chrome(&h_2b, &st_done);
            }
        },
    );
}
