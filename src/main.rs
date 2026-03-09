use raylib::prelude::*;
use std::path::Path;
use std::fs;

struct Emulator {
    rom_path: String,
    scale: u32,
    width: u32,
    height: u32,
    window_width: u32,
    window_height: u32,
    fps: u32,
    cpu_hz: u32,
    rl: RaylibHandle,
    thread: RaylibThread,
    memory: [u8; 4096],
    v: [u8; 16],
    i: u16,
    pc: u16,
    stack: Vec<u16>,
    delay_timer: u8,
    sound_timer: u8,
    display: [u8; 64 * 32],
    keys: [u8; 16],
}

impl Emulator {
    fn new(rom_path: &str) -> Self {
        let title = Path::new(rom_path)
            .file_stem()
            .unwrap()
            .to_str()
            .unwrap();

        let scale = 20u32;
        let width = 64u32;
        let height = 32u32;

        let (rl, thread) = raylib::init()
            .size((width * scale) as i32, (height * scale) as i32)
            .title(title)
            .build();

        let fontset: [u8; 80] = [
            0xF0, 0x90, 0x90, 0x90, 0xF0, // 0
            0x20, 0x60, 0x20, 0x20, 0x70, // 1
            0xF0, 0x10, 0xF0, 0x80, 0xF0, // 2
            0xF0, 0x10, 0xF0, 0x10, 0xF0, // 3
            0x90, 0x90, 0xF0, 0x10, 0x10, // 4
            0xF0, 0x80, 0xF0, 0x10, 0xF0, // 5
            0xF0, 0x80, 0xF0, 0x90, 0xF0, // 6
            0xF0, 0x10, 0x20, 0x40, 0x40, // 7
            0xF0, 0x90, 0xF0, 0x90, 0xF0, // 8
            0xF0, 0x90, 0xF0, 0x10, 0xF0, // 9
            0xF0, 0x90, 0xF0, 0x90, 0x90, // A
            0xE0, 0x90, 0xE0, 0x90, 0xE0, // B
            0xF0, 0x80, 0x80, 0x80, 0xF0, // C
            0xE0, 0x90, 0x90, 0x90, 0xE0, // D
            0xF0, 0x80, 0xF0, 0x80, 0xF0, // E
            0xF0, 0x80, 0xF0, 0x80, 0x80, // F
        ];

        let mut memory = [0u8; 4096];
        memory[0x50..0x50 + fontset.len()].copy_from_slice(&fontset);

        let mut emu = Self {
            rom_path: rom_path.to_string(),
            scale,
            width,
            height,
            window_width: width * scale,
            window_height: height * scale,
            fps: 60,
            cpu_hz: 600,
            rl,
            thread,
            memory,
            v: [0; 16],
            i: 0,
            pc: 0x200,
            stack: Vec::new(),
            delay_timer: 0,
            sound_timer: 0,
            display: [0; 64 * 32],
            keys: [0; 16],
        };

        emu.load_rom();
        emu
    }

    fn load_rom(&mut self) {
        let bytes = fs::read(&self.rom_path).unwrap();
        self.memory[0x200..0x200 + bytes.len()].copy_from_slice(&bytes);
    }

    fn cycle(&mut self) {
        // Fetch
        let opcode: u16 = (self.memory[self.pc as usize] as u16) << 8
                        | (self.memory[self.pc as usize + 1] as u16);
        self.pc += 2;

        // Decode
        let nnn = opcode & 0x0FFF;
        let nn  = (opcode & 0x00FF) as u8;
        let n   = (opcode & 0x000F) as usize;
        let x   = ((opcode & 0x0F00) >> 8) as usize;
        let y   = ((opcode & 0x00F0) >> 4) as usize;

        // Execute
        match opcode {
            // CLS
            0x00E0 => {
                self.display = [0; 64 * 32];
            }
            // RET
            0x00EE => {
                self.pc = self.stack.pop().unwrap();
            }
            _ => match opcode & 0xF000 {
                // SYS addr - ignored on modern interpreters
                0x0000 => {}
                // JP addr
                0x1000 => self.pc = nnn,
                // CALL addr
                0x2000 => {
                    self.stack.push(self.pc);
                    self.pc = nnn;
                }
                // SE Vx, byte
                0x3000 => {
                    if self.v[x] == nn { self.pc += 2; }
                }
                // SNE Vx, byte
                0x4000 => {
                    if self.v[x] != nn { self.pc += 2; }
                }
                // SE Vx, Vy
                0x5000 => {
                    if self.v[x] == self.v[y] { self.pc += 2; }
                }
                // LD Vx, byte
                0x6000 => self.v[x] = nn,
                // ADD Vx, byte
                0x7000 => self.v[x] = self.v[x].wrapping_add(nn),
                // 8XY_ operations
                0x8000 => match opcode & 0xF00F {
                    // LD Vx, Vy
                    0x8000 => self.v[x] = self.v[y],
                    // OR Vx, Vy
                    0x8001 => {
                        self.v[x] |= self.v[y];
                        self.v[0xF] = 0;
                    }
                    // AND Vx, Vy
                    0x8002 => {
                        self.v[x] &= self.v[y];
                        self.v[0xF] = 0;
                    }
                    // XOR Vx, Vy
                    0x8003 => {
                        self.v[x] ^= self.v[y];
                        self.v[0xF] = 0;
                    }
                    // ADD Vx, Vy
                    0x8004 => {
                        let sum = self.v[x] as u16 + self.v[y] as u16;
                        let carry = if sum > 255 { 1 } else { 0 };
                        self.v[x] = (sum & 0xFF) as u8;
                        self.v[0xF] = carry;
                    }
                    // SUB Vx, Vy
                    0x8005 => {
                        let not_borrow = if self.v[x] >= self.v[y] { 1 } else { 0 };
                        self.v[x] = self.v[x].wrapping_sub(self.v[y]);
                        self.v[0xF] = not_borrow;
                    }
                    // SHR Vx
                    0x8006 => {
                        let lsb = self.v[x] & 0x1;
                        self.v[x] >>= 1;
                        self.v[0xF] = lsb;
                    }
                    // SUBN Vx, Vy
                    0x8007 => {
                        let not_borrow = if self.v[y] >= self.v[x] { 1 } else { 0 };
                        self.v[x] = self.v[y].wrapping_sub(self.v[x]);
                        self.v[0xF] = not_borrow;
                    }
                    // SHL Vx
                    0x800E => {
                        let msb = (self.v[x] >> 7) & 0x1;
                        self.v[x] <<= 1;
                        self.v[0xF] = msb;
                    }
                    _ => println!("Unknown opcode: {:#06x}", opcode),
                }
                // SNE Vx, Vy
                0x9000 => {
                    if self.v[x] != self.v[y] { self.pc += 2; }
                }
                // LD I, addr
                0xA000 => self.i = nnn,
                // JP V0, addr
                0xB000 => self.pc = nnn + self.v[0] as u16,
                // RND Vx, byte
                0xC000 => {
                    let random: u8 = rand::random();
                    self.v[x] = random & nn;
                }
                // DRW Vx, Vy, nibble
                0xD000 => {
                    let vx = self.v[x] as usize;
                    let vy = self.v[y] as usize;
                    let mut flipped = 0u8;
                    for row in 0..n {
                        let sprite = self.memory[self.i as usize + row];
                        for col in 0..8usize {
                            if sprite & (0x80 >> col) != 0 {
                                let px = (vx + col) % 64;
                                let py = (vy + row) % 32;
                                let idx = px + py * 64;
                                if self.display[idx] == 1 {
                                    flipped = 1;
                                }
                                self.display[idx] ^= 1;
                            }
                        }
                    }
                    self.v[0xF] = flipped;
                }
                0xE000 => match opcode & 0xF0FF {
                    // SKP Vx
                    0xE09E => {
                        if self.keys[self.v[x] as usize] != 0 { self.pc += 2; }
                    }
                    // SKNP Vx
                    0xE0A1 => {
                        if self.keys[self.v[x] as usize] == 0 { self.pc += 2; }
                    }
                    _ => println!("Unknown opcode: {:#06x}", opcode),
                }
                0xF000 => match opcode & 0xF0FF {
                    // LD Vx, DT
                    0xF007 => self.v[x] = self.delay_timer,
                    // LD Vx, K
                    0xF00A => {
                        let mut key_pressed = false;
                        for j in 0..16 {
                            if self.keys[j] != 0 {
                                self.v[x] = j as u8;
                                key_pressed = true;
                                break;
                            }
                        }
                        if !key_pressed {
                            self.pc -= 2;
                        }
                    }
                    // LD DT, Vx
                    0xF015 => self.delay_timer = self.v[x],
                    // LD ST, Vx
                    0xF018 => self.sound_timer = self.v[x],
                    // ADD I, Vx
                    0xF01E => self.i += self.v[x] as u16,
                    // LD F, Vx
                    0xF029 => self.i = 0x50 + (self.v[x] as u16 * 5),
                    // LD B, Vx
                    0xF033 => {
                        let val = self.v[x];
                        self.memory[self.i as usize]     = val / 100;
                        self.memory[self.i as usize + 1] = (val / 10) % 10;
                        self.memory[self.i as usize + 2] = val % 10;
                    }
                    // LD [I], Vx
                    0xF055 => {
                        for j in 0..=x {
                            self.memory[self.i as usize + j] = self.v[j];
                        }
                    }
                    // LD Vx, [I]
                    0xF065 => {
                        for j in 0..=x {
                            self.v[j] = self.memory[self.i as usize + j];
                        }
                    }
                    _ => println!("Unknown opcode: {:#06x}", opcode),
                }
                _ => println!("Unknown opcode: {:#06x}", opcode),
            }
        }
    }

    fn run(&mut self) {
        let cpu_interval = 1_000_000.0 / self.cpu_hz as f64;  // microseconds
        let timer_interval = 1_000_000.0 / 60.0;
        let mut cpu_timer: f64 = 0.0;
        let mut timer_accumulator: f64 = 0.0;
        let mut last_time = std::time::Instant::now();

        let keymap = [
            (KeyboardKey::KEY_X,     0x0usize),
            (KeyboardKey::KEY_ONE,   0x1),
            (KeyboardKey::KEY_TWO,   0x2),
            (KeyboardKey::KEY_THREE, 0x3),
            (KeyboardKey::KEY_Q,     0x4),
            (KeyboardKey::KEY_W,     0x5),
            (KeyboardKey::KEY_E,     0x6),
            (KeyboardKey::KEY_R,     0xD),
            (KeyboardKey::KEY_A,     0x7),
            (KeyboardKey::KEY_S,     0x8),
            (KeyboardKey::KEY_D,     0x9),
            (KeyboardKey::KEY_F,     0xE),
            (KeyboardKey::KEY_Y,     0xA),
            (KeyboardKey::KEY_C,     0xB),
            (KeyboardKey::KEY_FOUR,  0xC),
            (KeyboardKey::KEY_V,     0xF),
        ];

        while !self.rl.window_should_close() {
            let now = std::time::Instant::now();
            let dt = now.duration_since(last_time).as_micros() as f64;
            last_time = now;
            cpu_timer += dt;
            timer_accumulator += dt;

            // Input
            for (key, chip8_key) in &keymap {
                self.keys[*chip8_key] = if self.rl.is_key_down(*key) { 1 } else { 0 };
            }

            // CPU cycles
            while cpu_timer > cpu_interval {
                self.cycle();
                cpu_timer -= cpu_interval;
            }

            // Timers at 60Hz
            while timer_accumulator > timer_interval {
                if self.delay_timer > 0 { self.delay_timer -= 1; }
                if self.sound_timer > 0 { self.sound_timer -= 1; }
                timer_accumulator -= timer_interval;
            }

            // Draw every frame — raylib is double buffered, must always redraw
            let mut d = self.rl.begin_drawing(&self.thread);
            d.clear_background(Color::BLACK);
            for y in 0..32usize {
                for x in 0..64usize {
                    if self.display[x + y * 64] == 1 {
                        d.draw_rectangle(
                            (x * self.scale as usize) as i32,
                            (y * self.scale as usize) as i32,
                            self.scale as i32,
                            self.scale as i32,
                            Color::WHITE,
                        );
                    }
                }
            }
        }
    }
}

fn main() {
    let mut app = Emulator::new("roms/PONG2");
    app.run();
}
