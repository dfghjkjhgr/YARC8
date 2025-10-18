use macroquad::prelude::*;
use macroquad::input::KeyCode::*;
use std::io::prelude::*;
use std::fs::File;
use std::time::SystemTime;
use ::rand::prelude::*;
use std::env;
use std::cmp;

const SUPER_CHIP_BEHAVIOR: bool = true;
const SCREEN_SIZE: (usize, usize) = (64, 32);
const FRAME_RATE: i32 = 10;
#[macroquad::main("Chip8")]
async fn main() {
    let args: Vec<String> = env::args().collect();
    let mut rom = File::open(&args[1]).expect("ROM not found");

    let font = [0xF0, 0x90, 0x90, 0x90, 0xF0, // 0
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
    0xF0, 0x80, 0xF0, 0x80, 0x80];  // F


    let mut buffer = [0; 3584];

    rom.read(&mut buffer[..]).expect("Unable to read rom");
    let mut memory: [u8; 4096] = [0; 4096];
    
    for i in 0..(rom.metadata().unwrap().len()) {
	if i >= 0x050 && i <= 0x09F {
	    memory[i as usize] = font[(i - 0x050) as usize];
	};
	memory[(i + 512) as usize] = buffer[i as usize];
    };
    
    let mut program_counter: usize = 512;
    let mut stack: Vec<usize> = Vec::new();
    let mut general_registers: [u8; 16] = [0; 16];
    let mut screen: [bool; SCREEN_SIZE.0 * SCREEN_SIZE.1] = [false; SCREEN_SIZE.0 * SCREEN_SIZE.1];
    let mut index: usize = 0;
    let mut image = Image::gen_image_color(SCREEN_SIZE.0 as u16, SCREEN_SIZE.1 as u16, BLACK);
    let texture = Texture2D::from_image(&image);
    let mut rng = ::rand::rng();
    let mut sound_timer = 0;
    let mut delay_timer: u8 = 0;
    texture.set_filter(FilterMode::Nearest);
    let mut time = SystemTime::now();
    let debug_image = load_texture("./transparent.png").await.expect("No debug grid found");
    let mut frame_counter = 0;
	
    loop {
	let first_byte = memory[program_counter];
	let second_byte = memory[program_counter + 1];
	let opcode: usize = (first_byte as usize) << 8 | (second_byte as usize);
	let (n1, n2, n3, n4) = decode_instruction(opcode);
	let memory_address = opcode & 0x0FFF;
	
	program_counter += 2;
	match (n1, n2, n3, n4) {
	    // CLR
	    (0x0, 0x0, 0xE, 0x0) => {
		image = Image::gen_image_color(SCREEN_SIZE.0 as u16, SCREEN_SIZE.1 as u16, BLACK);
		for i in 0..(screen.len() - 1) {
		    screen[i] = false;
		}
	    },
	    // JUMP
	    (0x1, _, _, _) => {
		program_counter = memory_address;
	    },
	    // SET
	    (0x8, _, _, 0x0) => {
		general_registers[n2] = general_registers[n3];
	    },
	    // OR
	    (0x8, _, _, 0x1) => {
		general_registers[n2] = general_registers[n2] | general_registers[n3];
	    },
	    (0x8, _, _, 0x2) => {
		general_registers[n2] = general_registers[n2] & general_registers[n3];
	    },
	    (0x8, _, _, 0x3) => {
		general_registers[n2] = general_registers[n2] ^ general_registers[n3];
	    },
	    (0x8, _, _, 0x4) => {
		let (result, was_overflow) = general_registers[n2].overflowing_add(general_registers[n3]);
		general_registers[n2] = result; general_registers[0xF] = was_overflow as u8;
	    },
	    (0x8, _, _, 0x5) => {
		let (result, was_overflow) = general_registers[n2].overflowing_sub(general_registers[n3]);
		general_registers[n2] = result; general_registers[0xF] = !was_overflow as u8;
	    },
	    (0x8, _, _, 0x6) => {
		if SUPER_CHIP_BEHAVIOR == false {
		    general_registers[n2] = general_registers[n3];
		}		
		general_registers[0xF] = general_registers[n2] & 0b00000001;
		general_registers[n2] = general_registers[n2] >> 1;
	    },
	    (0x8, _, _, 0x7) => {
		let (result, was_overflow) = general_registers[n3].overflowing_sub(general_registers[n2]);
		general_registers[n2] = result; general_registers[0xF] = !was_overflow as u8; /* Weird quirk with chip8;
		if the first number is larger than the second, then the carry flag is turned on */
	    },
	    (0x8, _, _, 0xE) => {
		if SUPER_CHIP_BEHAVIOR == false {
		    general_registers[n2] = general_registers[n3];
		}
		// This is inconsistent, but I'm tired, gimme a break
		general_registers[0xF] = (general_registers[n2] & 0b10000000) >> 7;
		general_registers[n2] = general_registers[n2] << 1;
		// TODO: set VF register to the bit that was shifted out; there's a smart
		// way to do this, but I can't think of it at the moment
	    },
	    // LD Vx, Vy
	    (0x6, _, _, _) => {
		general_registers[n2] = second_byte;
	    },
	    // ADD		// Clear screen here
	    (0x7, _, _, _) => {
		(general_registers[n2], _) = general_registers[n2].overflowing_add(second_byte);
	    },
	    // LD I, addr
	    (0xA, _, _, _) => {
		index = memory_address;
	    },
	    (0xB, _, _, _) => {
		if SUPER_CHIP_BEHAVIOR == true {
		    program_counter = memory_address + general_registers[n2] as usize;
		} else {
		    program_counter = memory_address + general_registers[0] as usize;
		}
	    },
	    (0xC, _, _, _) => {
		general_registers[n2] = rng.random_range(0..second_byte) & second_byte;
	    },
	    
	    // Display instruction
	    (0xD, _, _, _) => {
		// probably broken
		let sprite = &memory[index..(index + n4)];
		let x = (general_registers[n2] % 64) as usize;
		let y = (general_registers[n3] % 32) as usize;
		general_registers[0xF] = 0;
		for row_index in 0..n4 {
		    // TODO: Convert memory into u8s and use bit shifting instead of whatever this abomination is.
		    // But I should focus on getting it to work before 
		    for bit_index in 0..8 {
			// get the bit of the sprite we are writing to the screen
			if (x + bit_index) >= SCREEN_SIZE.0 {
			    // Don't wrap drawing the pixels onto the other side
			    break;
			}
			
			let index = ((SCREEN_SIZE.0 * (y + row_index)) + (x + bit_index)) % 2048;
			let bit = if ((sprite[row_index] >> (7 - bit_index)) & 0x01) == 1 {true} else {false};
			let current_pixel = screen[index];
			screen[index] = current_pixel ^ bit;

			image.set_pixel(
			    ((x+bit_index)) as u32,
			    ((y+row_index)) as u32,
			    if screen[index] == true {WHITE} else {BLACK}
			);

			// set carry flag
			if current_pixel == true && (current_pixel ^ bit) == false {
			    general_registers[0xF] = 1;
			};
			
		    };
		};
		// This is probably the bottleneck performance wise
				
	    },
	    (0x3, _, _, _) => {
		if general_registers[n2] == second_byte {
		    program_counter += 2;
		};	
	    },
	    (0x4, _, _, _) => {
		if general_registers[n2] != second_byte {
		    program_counter += 2;
		};	
	    },
	    (0x5, _, _, 0) => {
		if general_registers[n2] == general_registers[n3] {
		    program_counter += 2;
		};	
	    },
	    (0x9, _, _, 0) => {
		if general_registers[n2] != general_registers[n3] {
		    program_counter += 2;
		};	
	    },
	    (0xE, _, 0x9, 0xE) => {
		let keys = get_keys_down();
		if keys.contains(&hex_to_key(general_registers[n2] as usize)) {
		    program_counter += 2;
		};
	    },
	    // Jump if key is not pressed
	    (0xE, _, 0xA, 0x1) => {
		let keys = get_keys_down();
		if !keys.contains(&hex_to_key(general_registers[n2] as usize)) {
		    program_counter += 2;
		};
	    },
	    // Get key
	    (0xF, _, 0x0, 0xA) => {
		loop {
		    let keys = get_keys_down();
		    if keys.len() != 0 {
			for key in keys.iter() {
			    general_registers[n2] = key_to_hex(*key);
			}
			break;
		    };
		}
	    },
	    (0xF, _, 0x1, 0xE) => {
		let result = index + general_registers[n2] as usize;
		if result <= 0x1000 {
		    general_registers[0xF] = 1;
		}
		index = result % 0x1000;
		 // general_registers[0xF] = was_overflow as u8;
	    },
	    // Load into memory
	    (0xF, _, 0x5, 0x5) => {
		for (i, contents) in general_registers.iter().enumerate() {
		    // There probably is a better way of doing this...		 
		    memory[index + i] = *contents;
		    if i == n2 {
			break;
		    }
		}
	    },
	    (0xF, _, 0x6, 0x5) => {
		for i in 0x0..(n2 + 1) /* I am an idiot, the upper value is exclusive) */ {
		    general_registers[i] = memory[index + i];
		    /*if SUPER_CHIP_BEHAVIOR == false {
			index = i;
		    }*/
		}
	    },
	    (0xF, _, 0x3, 0x3) => {
		let first: u8 = general_registers[n2] / 100;
		let second: u8 = (general_registers[n2] % 100) / 10;
		let third: u8 = (general_registers[n2] % 100) % 10;
		for (i, number) in [first, second, third].iter().enumerate() {
		    memory[index + i] = *number;
		}
	    },
	    // Font character
	    (0xF, _, 0x2, 0x9) => {
		index = 0x050 + (n2 * 5);
	    },
	    (0xF, _, 0x0, 0x7) => {
		general_registers[n2] = delay_timer;
	    },
	    (0xF, _, 0x1, 0x5) => {
		delay_timer = general_registers[n2];
	    },
	    (0xF, _, 0x1, 0x8) => {
		sound_timer = general_registers[n2];
	    },
	    (0x2, _, _, _) => {
		stack.push(program_counter);
		program_counter = memory_address;
	    },
	    (0x0, 0x0, 0xE, 0xE) => {
		program_counter = stack.pop().unwrap_or(program_counter);
	    },
	    other => unimplemented!("Instruction not implemented: {:#x?}", other),	    
	    
	}
	let elapsed_time = time.elapsed().expect("TIME WENT BACKWARDS").as_millis();
	// should run at roughfully 60 hertz
	if elapsed_time >= 10 {
	    time = SystemTime::now();
	    delay_timer = delay_timer.saturating_sub(1);
	}

	frame_counter += 1;
	if frame_counter == FRAME_RATE {
	    frame_counter = 0;

	    texture.update(&image);

	    draw_texture_ex(&texture, 0., screen_height() / 4.0, WHITE, DrawTextureParams {
		dest_size: Some(vec2(screen_width(), screen_height() / 2.0)),
		..Default::default()
	    });

	    draw_texture_ex(&debug_image, 0., screen_height() / 4.0, WHITE, DrawTextureParams {
		dest_size: Some(vec2(screen_width(), screen_height() / 2.0)),
		..Default::default()
	    });
	    
	    next_frame().await;
	}
	//println!("Executed instruction 0x{:x}{:x}{:x}{:x}", n1,n2,n3,n4); 
    }
}
fn hex_to_key(hex: usize) -> KeyCode {
    match hex {
	0x0 => X,
	0x1 => Key1,
	0x2 => Key2,
	0x3 => Key3,
	0x4 => Q,
	0x5 => W,
	0x6 => E,
	0x7 => A,
	0x8 => S,
	0x9 => D,
	0xA => Z,
	0xB => C,
	0xC => Key4,
	0xD => R,
	0xE => F,
	0xF => V,
	_ => {panic!("Non-hex key requested!");}
	    
    }
}

fn key_to_hex(key: KeyCode) -> u8 {
    match key {
	X => 0x0,
	Key1 => 0x1,
	Key2 => 0x2,
	Key3 => 0x3,
	Q => 0x4,
	W => 0x5,
	E => 0x6,
	A => 0x7,
	S => 0x8,
	D => 0x9,
	Z => 0xA,
	C => 0xB,
	Key4 => 0xC,
	R => 0xD,
	F => 0xE,
	V => 0xF,
	_ => {panic!("Non-hex key requested!");}
	    
    }
}
	
	
fn decode_instruction(opcode: usize) -> (usize, usize, usize, usize) {
    (((opcode & 0xF000) >> 12) as usize,
     ((opcode & 0x0F00) >> 8) as usize,
     ((opcode & 0x00F0) >> 4) as usize,
     (opcode & 0x000F) as usize) 
}


