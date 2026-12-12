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
                    "quit" | "exit" | "close" => {
                        quit = true;
                    },
                    "uci" => {
                        quit = uci_loop();
                    },
                    "user" => {
                        quit = user_loop();
                    },
                    "etourn" => {
                        quit = etourn_loop();
                    },
                    "help" => {
                        println!("uci    - use Universal Chess Interface");
                        println!("user   - use console interface from Vale v0.1.1-beta (untested)");
                        println!("etourn - use temporary framework for testing different HCE weights");
                        println!("quit   - close the program");
                    },
                    _ => {
                        println!("Error (usage: help | uci | user | etourn | quit)");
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
