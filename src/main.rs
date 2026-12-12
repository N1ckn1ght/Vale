mod bitboard;
mod lookups;
mod board;
mod zobrist;
mod eval;
mod engine;
mod clock;
mod uci;
mod etourn;
mod user;

use std::io::stdin;

use crate::{etourn::etourn_loop, user::user_loop, uci::uci_loop};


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
                        quit = user_loop();
                    },
                    "etourn" => {
                        quit = etourn_loop();
                    }
                    _ => {
                        println!("Error (usage: uci | human | etourn | quit)");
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
