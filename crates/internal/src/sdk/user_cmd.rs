//! Standard GoldSrc `usercmd_t` from `usercmd.h` (`#[repr(C)]`, 32-bit ABI).

use crate::sdk::vector::Vec3;

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct UserCmd {
    pub lerp_msec: i16,
    pub msec: u8,
    pub _pad0: u8,
    pub viewangles: Vec3,
    pub forwardmove: f32,
    pub sidemove: f32,
    pub upmove: f32,
    pub lightlevel: u8,
    pub _pad1: u8,
    pub buttons: u16,
    pub impulse: u8,
    pub weaponselect: u8,
    pub _pad2: [u8; 2],
    pub impact_index: i32,
    pub impact_position: Vec3,
}
