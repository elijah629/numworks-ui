#![no_std]
#![no_main]

use numworks_ui::{
    components::{header, key_footer, menu_row},
    eadk::{input::Event, Epsilon},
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

static mut FRAME: Frame = Frame::new();

#[no_mangle]
pub extern "C" fn main() {
    // Epsilon invokes one app entry point at a time; no interrupt accesses FRAME.
    let screen = unsafe { &mut *core::ptr::addr_of_mut!(FRAME) };
    screen.begin_session();
    let mut hardware = Epsilon::new();
    let accent = session_accent(hardware.system().random_u32());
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
            screen.present(&mut hardware, accent);
        }
        let key = hardware
            .input()
            .poll(core::time::Duration::from_secs(60))
            .event;
        redraw = true;
        match key {
            Event::Up => selected = (selected + 2) % 3,
            Event::Down => selected = (selected + 1) % 3,
            Event::Back | Event::Home | Event::Terminate => break,
            Event::Power => screen.invalidate(),
            _ => redraw = false,
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    let mut hardware = Epsilon::new();
    loop {
        hardware
            .clock()
            .sleep(core::time::Duration::from_millis(50));
    }
}
