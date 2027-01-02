//! Animation Fixer: aligns client `StudioSetupBones` animation state to server `SV_StudioSetupBones`
//! (disabling the 0.2s `prevsequence` transition blend and syncing latched blending/controllers)
//! without altering interpolated `ent->origin` / `ent->angles`.

use crate::core::offsets::{cl_entity, entity_state, latched};

pub struct AnimRestore {
    ent: usize,
    old_prevanimtime: f32,
    old_sequencetime: f32,
    old_prevsequence: i32,
    old_prevframe: f32,
    old_prevcontroller: [u8; 4],
    old_prevblending: [u8; 2],
}

impl Drop for AnimRestore {
    fn drop(&mut self) {
        if self.ent == 0 {
            return;
        }
        let base = self.ent as *mut u8;
        unsafe {
            write_f32(
                base,
                cl_entity::LATCHED + latched::PREVANIMTIME,
                self.old_prevanimtime,
            );
            write_f32(
                base,
                cl_entity::LATCHED + latched::SEQUENCETIME,
                self.old_sequencetime,
            );
            write_i32(
                base,
                cl_entity::LATCHED + latched::PREVSEQUENCE,
                self.old_prevsequence,
            );
            write_f32(
                base,
                cl_entity::LATCHED + latched::PREVFRAME,
                self.old_prevframe,
            );
            write_bytes(
                base,
                cl_entity::LATCHED + latched::PREVCONTROLLER,
                &self.old_prevcontroller,
            );
            write_bytes(
                base,
                cl_entity::LATCHED + latched::PREVBLENDING,
                &self.old_prevblending,
            );
        }
    }
}

#[inline]
unsafe fn read_f32(base: *const u8, off: usize) -> f32 {
    unsafe { base.add(off).cast::<f32>().read_unaligned() }
}

#[inline]
unsafe fn write_f32(base: *mut u8, off: usize, v: f32) {
    unsafe { base.add(off).cast::<f32>().write_unaligned(v) };
}

#[inline]
unsafe fn read_i32(base: *const u8, off: usize) -> i32 {
    unsafe { base.add(off).cast::<i32>().read_unaligned() }
}

#[inline]
unsafe fn write_i32(base: *mut u8, off: usize, v: i32) {
    unsafe { base.add(off).cast::<i32>().write_unaligned(v) };
}

#[inline]
unsafe fn read_bytes<const N: usize>(base: *const u8, off: usize) -> [u8; N] {
    let mut out = [0u8; N];
    unsafe { std::ptr::copy_nonoverlapping(base.add(off), out.as_mut_ptr(), N) };
    out
}

#[inline]
unsafe fn write_bytes<const N: usize>(base: *mut u8, off: usize, src: &[u8; N]) {
    unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), base.add(off), N) };
}

/// Syncs `latched` fields to `curstate` and expires the 0.2s `prevsequence` blend window
/// (`sequencetime = client_time - 1.0`) so rendered bones match server `SV_StudioSetupBones`.
pub fn apply(ent: *mut u8, client_time: f32) -> Option<AnimRestore> {
    if ent.is_null() {
        return None;
    }
    let cs = cl_entity::CURSTATE;
    let lb = cl_entity::LATCHED;

    let cs_seq = unsafe { read_i32(ent, cs + entity_state::SEQUENCE) };
    let cs_frame = unsafe { read_f32(ent, cs + entity_state::FRAME) };
    let cs_animtime = unsafe { read_f32(ent, cs + entity_state::ANIMTIME) };
    let cs_controller: [u8; 4] = unsafe { read_bytes(ent, cs + entity_state::CONTROLLER) };
    let cs_blending: [u8; 2] = unsafe { read_bytes(ent, cs + entity_state::BLENDING) };

    let restore = AnimRestore {
        ent: ent as usize,
        old_prevanimtime: unsafe { read_f32(ent, lb + latched::PREVANIMTIME) },
        old_sequencetime: unsafe { read_f32(ent, lb + latched::SEQUENCETIME) },
        old_prevsequence: unsafe { read_i32(ent, lb + latched::PREVSEQUENCE) },
        old_prevframe: unsafe { read_f32(ent, lb + latched::PREVFRAME) },
        old_prevcontroller: unsafe { read_bytes(ent, lb + latched::PREVCONTROLLER) },
        old_prevblending: unsafe { read_bytes(ent, lb + latched::PREVBLENDING) },
    };

    // Expire GoldSrc's 0.2s previous-sequence slerp (`clTime < sequencetime + 0.2`) so
    // the model renders 100% `curstate.sequence`, matching server-side hitboxes.
    let expired_seq_time = if client_time > 1.0 {
        client_time - 1.0
    } else {
        0.0
    };

    unsafe {
        write_f32(ent, lb + latched::PREVANIMTIME, cs_animtime);
        write_f32(ent, lb + latched::SEQUENCETIME, expired_seq_time);
        write_i32(ent, lb + latched::PREVSEQUENCE, cs_seq);
        write_f32(ent, lb + latched::PREVFRAME, cs_frame);
        write_bytes(ent, lb + latched::PREVCONTROLLER, &cs_controller);
        write_bytes(ent, lb + latched::PREVBLENDING, &cs_blending);
    }
    Some(restore)
}
