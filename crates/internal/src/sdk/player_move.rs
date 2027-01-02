//! Safe reader for GoldSrc `playermove_s` fields using offsets from `core::offsets::pmove`.

use crate::core::offsets::pmove;
use crate::sdk::constants;
use crate::sdk::vector::Vec3;

#[derive(Debug, Default, Clone, Copy)]
pub struct PlayerMoveState {
    pub origin: Vec3,
    pub velocity: Vec3,
    pub view_ofs: Vec3,
    pub flags: i32,
    pub punchangle: Vec3,
    pub next_primary_attack: f32,
    pub in_duck: bool,
    pub fall_velocity: f32,
    pub usehull: i32,
    pub old_buttons: i32,
    pub dead: bool,
    pub spectator: bool,
    pub movetype: i32,
    pub maxspeed: f32,
    pub client_maxspeed: f32,
}

/// Reads live `playermove_s` state from the address of the global `playermove_s *` variable.
///
/// # Safety
/// Caller must ensure `pmove_var_addr` (if non-zero) points to a valid readable
/// `*const u8` holding either null or a live GoldSrc `playermove_s`.
#[inline]
pub unsafe fn read_state_from_ptr_var(pmove_var_addr: usize) -> Option<PlayerMoveState> {
    let pmove_var = pmove_var_addr as *const *const u8;
    if pmove_var.is_null() {
        return None;
    }
    let pmove = unsafe { pmove_var.read() };
    if pmove.is_null() {
        return None;
    }

    let mut flags = unsafe { pmove.add(pmove::FLAGS).cast::<i32>().read() };
    let onground = unsafe { pmove.add(pmove::ONGROUND).cast::<i32>().read() };
    if onground == -1 {
        flags &= !constants::FL_ONGROUND;
    } else {
        flags |= constants::FL_ONGROUND;
    }
    let orig = unsafe { pmove.add(pmove::ORIGIN).cast::<[f32; 3]>().read_unaligned() };
    let vel = unsafe { pmove.add(pmove::VELOCITY).cast::<[f32; 3]>().read_unaligned() };
    let vofs = unsafe { pmove.add(pmove::VIEW_OFS).cast::<[f32; 3]>().read_unaligned() };
    let pa = unsafe {
        pmove
            .add(pmove::PUNCHANGLE)
            .cast::<[f32; 3]>()
            .read_unaligned()
    };
    let next_primary_attack = unsafe {
        pmove
            .add(pmove::FL_NEXT_PRIMARY_ATTACK)
            .cast::<f32>()
            .read_unaligned()
    };
    let in_duck = unsafe { pmove.add(pmove::B_IN_DUCK).cast::<i32>().read() } != 0;
    let fall_velocity = unsafe {
        pmove
            .add(pmove::FL_FALL_VELOCITY)
            .cast::<f32>()
            .read_unaligned()
    };
    let usehull = unsafe { pmove.add(pmove::USEHULL).cast::<i32>().read() };
    let old_buttons = unsafe { pmove.add(pmove::OLD_BUTTONS).cast::<i32>().read() };
    let dead = unsafe { pmove.add(pmove::DEAD).cast::<i32>().read() } != 0;
    let spectator = unsafe { pmove.add(pmove::SPECTATOR).cast::<i32>().read() } != 0;
    let movetype = unsafe { pmove.add(pmove::MOVETYPE).cast::<i32>().read() };
    let maxspeed = unsafe { pmove.add(pmove::MAXSPEED).cast::<f32>().read_unaligned() };
    let client_maxspeed = unsafe {
        pmove
            .add(pmove::CLIENT_MAXSPEED)
            .cast::<f32>()
            .read_unaligned()
    };

    Some(PlayerMoveState {
        origin: Vec3::new(orig[0], orig[1], orig[2]),
        velocity: Vec3::new(vel[0], vel[1], vel[2]),
        view_ofs: Vec3::new(vofs[0], vofs[1], vofs[2]),
        flags,
        punchangle: Vec3::new(pa[0], pa[1], pa[2]),
        next_primary_attack,
        in_duck,
        fall_velocity,
        usehull,
        old_buttons,
        dead,
        spectator,
        movetype,
        maxspeed,
        client_maxspeed,
    })
}
