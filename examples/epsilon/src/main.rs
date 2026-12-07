#![no_std]
#![no_main]

use numworks_ui::{
    components::{header, key_footer, menu_row},
    display::{random, EadkDisplay},
    icons::KeyGlyph,
    render::Frame,
    theme::{session_accent, ACCENT},
};

#[used]
#[link_section = ".rodata.eadk_app_name"]
static NAME: [u8; 8] = *b"UI Demo\0";

#[used]
#[link_section = ".rodata.eadk_api_level"]
static API: u32 = 0;

#[used]
#[link_section = ".rodata.eadk_app_icon"]
static ICON: [u8; include_bytes!("../assets/demo.nwi").len()] =
    *include_bytes!("../assets/demo.nwi");

extern "C" {
    fn eadk_event_get(timeout: *mut i32) -> u16;
}

static mut FRAME: Frame = Frame::new();

#[no_mangle]
pub extern "C" fn main() {
    // Epsilon invokes one app entry point at a time; no interrupt accesses FRAME.
    let screen = unsafe { &mut *core::ptr::addr_of_mut!(FRAME) };
    screen.begin_session();
    let accent = session_accent(random());
    let mut selected = 0;
    let mut redraw = true;
    loop {
        if redraw {
            header(screen, "Notebook", "Recent pages");
            for (i, label) in ["Field notes", "Sketchbook", "Reference"]
                .iter()
                .enumerate()
            {
                menu_row(screen, i, label, i == selected, ACCENT);
            }
            key_footer(
                screen,
                "",
                &[(KeyGlyph::Vertical, "Move"), (KeyGlyph::Back, "Exit")],
            );
            screen.present(&mut EadkDisplay, accent);
        }
        let mut timeout = 60_000;
        let key = unsafe { eadk_event_get(&mut timeout) };
        redraw = true;
        match key {
            1 => selected = (selected + 2) % 3,
            2 => selected = (selected + 1) % 3,
            5 | 6 | 217 => break,
            8 => screen.invalidate(),
            _ => redraw = false,
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {
        let mut timeout = 60_000;
        unsafe { eadk_event_get(&mut timeout) };
    }
}
