// Patches the editor's code in memory. Callers check the bytes they replace
// with `matches` first, so an editor build with other code is left alone.

use crate::sys::*;
use core::ffi::c_void;

/// The running editor's address for `addr`, an address in the Steam build
/// this was written against, which loads at 0x400000.
pub unsafe fn exe_addr(addr: usize) -> usize {
    GetModuleHandleW(core::ptr::null()) as usize - 0x40_0000 + addr
}

/// True when the editor's code at `addr` is `bytes`.
pub unsafe fn matches(addr: usize, bytes: &[u8]) -> bool {
    core::slice::from_raw_parts(addr as *const u8, bytes.len()) == bytes
}

unsafe fn write(addr: usize, bytes: &[u8]) {
    let mut old = 0;
    VirtualProtect(addr as *const c_void, bytes.len(), PAGE_EXECUTE_READWRITE, &mut old);
    core::ptr::copy_nonoverlapping(bytes.as_ptr(), addr as *mut u8, bytes.len());
    VirtualProtect(addr as *const c_void, bytes.len(), old, &mut old);
    FlushInstructionCache(GetCurrentProcess(), addr as *const c_void, bytes.len());
}

/// The operand of a jump or call to `to` whose next instruction is at `next`.
fn rel32(next: usize, to: usize) -> [u8; 4] {
    (to.wrapping_sub(next) as u32).to_le_bytes()
}

/// Points the `call rel32` at `site` to `target`. Returns the function it
/// called before.
pub unsafe fn redirect_call(site: usize, target: usize) -> usize {
    let previous = (site + 5).wrapping_add(core::ptr::read_unaligned((site + 1) as *const i32) as usize);
    write(site + 1, &rel32(site + 5, target));
    previous
}

/// Makes the function at `addr` jump to `target`. Its first `len` bytes,
/// whole instructions with no relative operands, move to a new piece of code
/// that runs them and jumps back. Returns that code's address: calling it
/// runs the original function.
pub unsafe fn detour(addr: usize, len: usize, target: usize) -> Option<usize> {
    let size = len + 5;
    let original = VirtualAlloc(core::ptr::null(), size, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as usize;
    if original == 0 {
        return None;
    }
    let mut code = core::slice::from_raw_parts(addr as *const u8, len).to_vec();
    code.push(0xe9);
    code.extend(rel32(original + size, addr + len));
    core::ptr::copy_nonoverlapping(code.as_ptr(), original as *mut u8, size);
    FlushInstructionCache(GetCurrentProcess(), original as *const c_void, size);

    let mut jump = vec![0x90; len];
    jump[0] = 0xe9;
    jump[1..5].copy_from_slice(&rel32(addr + 5, target));
    write(addr, &jump);
    Some(original)
}
