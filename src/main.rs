mod bitboard;
mod lookups;
mod board;
mod eval;
mod engine;
mod clock;
mod uci;

use std::io::stdin;

use crate::uci::uci_loop;


fn main() {
    let mut quit = false;
    loop {
        let mut input = String::new();
        match stdin().read_line(&mut input) {
            Ok(_goes_into_input_above) => {
                let line = input.to_lowercase();
                match line.trim() {
                    "quit" => {
                        quit = true;
                    },
                    "uci" => {
                        quit = uci_loop();
                    },
                    "human" => {
                        println!("Sorry, I'll reimplement this\nUse `uci` for now, `print` is available")
                    }
                    _ => {
                        println!("Error (usage: uci | human | quit)");
                    }
                };
            }
            Err(_no_updates_is_fine) => {

            }
        }
        if quit {
            break;
        }
    }
}
