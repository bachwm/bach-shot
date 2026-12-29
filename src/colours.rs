pub type Colour = [u8; 3];

#[derive(Clone, Copy)]
pub struct Colours {
    pub background: Colour,
    pub text: Colour,
    pub quiet_text: Colour,
    pub faint_text: Colour,
    pub accent: Colour,
    pub accent_end: Colour,
    pub accent_text: Colour,
    pub on_accent: Colour,
    pub glow: Colour,
    pub error: Colour,
}

pub const AURORA: Colours = Colours {
    background: [0x0b, 0x0f, 0x16],
    text: [0xff, 0xff, 0xff],
    quiet_text: [0xd5, 0xda, 0xea],
    faint_text: [0x57, 0x5b, 0x66],
    accent: [0x2f, 0xf0, 0xa8],
    accent_end: [0x9a, 0x86, 0xff],
    accent_text: [0xa8, 0xf0, 0xd2],
    on_accent: [0x05, 0x13, 0x0f],
    glow: [0x58, 0xd8, 0xc0],
    error: [0xff, 0xa0, 0x8f],
};
