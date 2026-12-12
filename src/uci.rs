use std::{collections::HashSet, io::stdin, sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc::{Sender, channel}}, thread, time::Instant};
use once_cell::sync::Lazy;

use crate::{bitboard::{GetBit, PopBit}, board::{Board, grb, transform_move, transform_move_back}, clock::{INFINITE_TIME, calc_time_to_think}, engine::{Engine, PLY_LIMIT}, eval::{HCEval, HCWeights, eval_failtest}, lookups::DIV_LOOKUP};


pub fn uci_loop() -> bool {
    print_greeting();
    let (tx, rx) = channel::<String>();  // not sure
    let abort = Arc::new(AtomicBool::new(true));
    let ponder = Arc::new(AtomicBool::new(false));

    let abort_listener_clone = Arc::clone(&abort);
    let ponder_listener_clone = Arc::clone(&ponder);

    let handle = thread::spawn(move || {
        let mut engine = Engine::default();
        engine.abort = Arc::clone(&abort);
        engine.ponder = Arc::clone(&ponder);
        let eval = HCEval::compile(&HCWeights::default());

        let eval_is_failing = eval_failtest(&eval, false);
        if eval_is_failing {
            println!("# Eval does NOT pass the tests, something is broken.");
        }

        for input in rx {
            let cmd = input.split_whitespace().collect::<Vec<&str>>();
            match cmd[0].to_lowercase().as_str() {
                "setoption" => {
                    if cmd.len() < 5 {
                        println!("Error (usage: setoption name OPTION value VALUE)");
                        continue;
                    }
                    match cmd[2].to_lowercase().as_str() {
                        "hash" => {
                            let mb = cmd[4].parse::<u32>().unwrap().clamp(1, 16384);
                            engine.set_hash_size(mb);
                        },
                        "hashthresh" => {
                            let depth = cmd[4].parse::<i8>().unwrap().clamp(1, 82) - 1;
                            engine.set_hash_threshold(depth, -1);
                        },
                        "hashrewritethresh" => {
                            let depth = cmd[4].parse::<i8>().unwrap().clamp(1, 82) - 1;
                            engine.set_hash_threshold(-1, depth);
                        }
                        _ => {
                            println!("Error (no such option): {}", cmd[2]);
                        }
                    }
                },
                "ucinewgame" => {
                    engine.clear(true);
                },
                "position" => {
                    if cmd.len() < 2 {
                        println!("Error (this command requires arguments): position");
                        continue;
                    }
                    match cmd[1].to_lowercase().as_str() {
                        "ken" => {
                            if cmd.len() < 3 {
                                println!("Error (this argument requires parameter): ken");
                                continue;
                            }
                            let mut last_index = 3;
                            for arg in cmd.iter().skip(3) {
                                if arg == &"moves" {
                                    break;
                                }
                                last_index += 1;
                            }
                            let ken = cmd[2..last_index].join(" ");
                            engine.set_ken(&ken);
                            if cmd.len() < last_index + 2 {
                                continue;
                            }
                            parse_apply_moves(&cmd[last_index + 1..], &mut engine);
                        },
                        "startpos" => {
                            engine.clear(false);
                            if cmd.len() < 4 {
                                continue;
                            }
                            if cmd[2].to_lowercase().as_str() != "moves" {
                                println!("Error (unexpected argument): {}", cmd[2]);
                                continue;
                            }
                            parse_apply_moves(&cmd[3..], &mut engine);
                        },
                        "moves" => {
                            engine.clear(false);
                            if cmd.len() > 2 {
                                parse_apply_moves(&cmd[2..], &mut engine);
                            }
                        },
                        _ => {
                            println!("Error (unexpected argument): {}", cmd[1]);
                        }
                    }
                },
                "go" => {
                    let mut movetime: Option<u64> = None;
                    let mut wtime: Option<u64> = None;
                    let mut btime: Option<u64> = None;
                    let mut winc: Option<u64> = None;
                    let mut binc: Option<u64> = None;
                    let mut movestogo: Option<u64> = None;
                    let mut node_limit: u64 = 0;
                    let mut depth_limit: i8 = PLY_LIMIT as i8;
                    // let mut mate_flag = false;
                    // let mut searchmoves: Option<&[&str]> = None;
                    let mut ponder = false;
                    let mut show_eval = false;

                    // let mut last_arg_index = cmd.len();
                    for (i, arg) in cmd.iter().enumerate().skip(1).rev() {
                        if GO_ARGS.contains(arg.to_lowercase().as_str()) {
                            match cmd[i].to_lowercase().as_str() {
                                "searchmoves" => {
                                    println!("Error (searchmoves not yet implemented)");
                                },
                                "ponder" => {
                                    ponder = true;
                                },
                                "wtime" => {
                                    wtime = Some(cmd[i + 1].parse::<u64>().unwrap());
                                },
                                "btime" => {
                                    btime = Some(cmd[i + 1].parse::<u64>().unwrap());
                                },
                                "winc" => {
                                    winc = Some(cmd[i + 1].parse::<u64>().unwrap());
                                },
                                "binc" => {
                                    binc = Some(cmd[i + 1].parse::<u64>().unwrap());
                                },
                                "movestogo" => {
                                    movestogo = Some(cmd[i + 1].parse::<u64>().unwrap());
                                },
                                "depth" => {
                                    depth_limit = cmd[i + 1].parse::<usize>().unwrap().clamp(1, PLY_LIMIT) as i8;
                                },
                                "nodes" => {
                                    node_limit = cmd[i + 1].parse::<u64>().unwrap().max(1000);
                                },
                                "mate" => {
                                    depth_limit = (cmd[i + 1].parse::<usize>().unwrap().clamp(1, PLY_LIMIT >> 1) << 1) as i8;
                                    // mate_flag = true;
                                    movetime = Some(INFINITE_TIME);
                                },
                                "movetime" => {
                                    movetime = Some(cmd[i + 1].parse::<u64>().unwrap());
                                },
                                "infinite" => {
                                    movetime = Some(INFINITE_TIME);
                                },
                                "eval" => {
                                    // custom non-uci command
                                    show_eval = true;
                                },
                                _ => {
                                    // -- unreachable in this implementation
                                }
                            };
                            // last_arg_index = i;
                        }
                    }

                    engine.do_post = true;
                    engine.ponder.store(ponder, Ordering::Relaxed);
                    let time = calc_time_to_think(engine.board.turn, movetime, wtime, btime, winc, binc, movestogo);

                    let res = engine.go(&eval, time, depth_limit, node_limit);
                    print!("bestmove {}", res.bestmove);
                    if show_eval {
                        print!(" score {} {}", res.score_type, res.score_value);
                    }
                    print!(" ponder {}", res.ponder);
                    println!();
                },
                "glm" => {
                    // custom non-uci command
                    let mut mvs = engine.board.generate_legal_moves();
                    while mvs != 0 {
                        let mv = mvs.pop_bit();
                        print!("{} ", transform_move_back(mv));
                    }
                    println!();
                },
                "eval" => {
                    println!("{}", eval.eval(&engine.board));
                },
                "move" => {
                    // custom non-uci command
                    if cmd.len() < 2 {
                        println!("Error (this argument requires parameter): move");
                        continue;
                    }
                    let res = engine.try_move(transform_move(cmd[1].to_lowercase().as_str(), engine.board.generate_legal_moves()));
                    if !res {
                        println!("Error (illegal move): {}", cmd[1]);
                    }
                },
                "undo" => {
                    // custom non-uci command
                    let res = engine.try_undo();
                    if !res {
                        println!("Error (no moves made): undo")
                    }
                },
                "status" => {
                    // custom non-uci command
                    println!("{}", engine.board.status);
                },
                "quit" | "exit" => {
                    break;
                },
                "ken" => {
                    println!("{}", engine.board.export_ken());
                },
                "export" => {
                    let mut mode = 0;
                    if cmd.len() > 1 {
                        mode = cmd[1].parse::<u8>().unwrap_or(0).max(2);
                    }
                    println!("{}", engine.board.export_history(mode));
                },
                "perft" => {
                    if cmd.len() < 2 {
                        println!("Error (this argument requires parameter): depth");
                        continue;
                    }
                    let depth = cmd[1].parse::<u8>().unwrap_or(0);
                    uperft(depth);
                },
                "print" => {
                    print_board(&engine.board);
                },
                _ => {

                }
            }
        }
    });

    listen(&tx, abort_listener_clone, ponder_listener_clone);

    let _ = handle.join();
    true
}

/// Read loop
fn listen(tx: &Sender<String>, abort: Arc<AtomicBool>, ponder: Arc<AtomicBool>) {
    loop {
        let mut input = String::new();
        match stdin().read_line(&mut input) {
            Ok(_goes_into_input_above) => {
                
            },
            Err(_no_updates_is_fine) => {
                continue;
            }
        }
        let first = input.split_whitespace().next().unwrap_or("");
        match first.to_lowercase().as_str() {
            "isready" => {
                println!("readyok");
            },
            "ponderhit" => {
                ponder.store(false, Ordering::Relaxed);
            },
            "setoption" | "ucinewgame" | "position" | "go" | "eval" | "glm" | "move" | "undo" | "status" | "export" | "ken" | "perft" | "print" => {
                abort.store(true, Ordering::Relaxed);
                ponder.store(false, Ordering::Relaxed);
                tx.send(input).unwrap();
            },
            "stop" => {
                abort.store(true, Ordering::Relaxed);
                ponder.store(false, Ordering::Relaxed);
            },
            "quit" | "exit" => {
                abort.store(true, Ordering::Relaxed);
                ponder.store(false, Ordering::Relaxed);
                tx.send(input).unwrap();
                return;
            },
            "uci" => {
                print_greeting();
            },
            _ => {
                println!("Error (unknown command): {}", first);
            }
        }
    }
}

fn parse_apply_moves(moves: &[&str], engine: &mut Engine) {
    let moves = moves.join(" ");  // maybe I shouldn't just split and concat? Maybe.
    engine.set_history(&moves);
}

fn print_greeting() {
    println!("id name Vale v0.2-beta");
    println!("id author N1ckn1ght");
    println!("option name Hash type spin default 32 min 1 max 16384");
    println!("option name HashThresh type spin default 6 min 1 max 82");
    println!("option name HashRewriteThresh type spin default 12 min 1 max 82");
    println!("uciok");
}

static GO_ARGS: Lazy<HashSet<&'static str>> = Lazy::new(|| {
    HashSet::from([
        "searchmoves",
        "ponder",
        "wtime",
        "btime",
        "winc",
        "binc",
        "movestogo",
        "depth",
        "nodes",
        "mate",
        "movetime",
        "infinite",
        "eval"
    ])
});

pub fn uperft(x: u8) {
    let mut board = Board::default();

    let timer = Instant::now();
    let mut mvc: u64 = 0;
    for i in 1..=x {
        let cmvc = board.perft(i);
        println!("depth = {}, legal moves counted = {}", i, cmvc);
        mvc += cmvc;
    }
    let time = timer.elapsed().as_millis() as u64;
    println!("moves = {}, time = {} ms", mvc, time);
    println!("speed = {}.{}mps", mvc / time / 1000, mvc / time % 1000);
}

fn get_char(board: &Board, legals: u128, bit: u8) -> char {
    if board.global[0].get_bit(DIV_LOOKUP[bit as usize]) != 0 {
        return 'X';
    }
    if board.global[1].get_bit(DIV_LOOKUP[bit as usize]) != 0 {
        return 'O';
    }
    if board.global[2].get_bit(DIV_LOOKUP[bit as usize]) != 0 {
        return '/';
    }
    if board.locals[0].get_bit(bit) != 0 {
        return 'x';
    }
    if board.locals[1].get_bit(bit) != 0 {
        return 'o';
    }
    if legals.get_bit(bit) != 0 {
        return '.'
    }
    ' '
}

fn print_board(board: &Board) {
    let legals = board.generate_legal_moves();
    for rank in (0..9).rev() {
        match rank {
            2 | 5 | 8 => {
                println!("  +-------+-------+-------+");
                print!("{} ", rank + 1);
            },
            _ => {
                print!("{} ", rank + 1);
            }
        }
        for file in 0..9 {
            let realbit = grb(rank, file);
            match file {
                0 | 3 | 6 => {
                    print!("| {} ", get_char(board, legals, realbit));
                },
                8 => {
                    println!("{} |", get_char(board, legals, realbit));
                }
                _ => {
                    print!("{} ", get_char(board, legals, realbit));
                }
            }
        }
    }
    println!("  +-------+-------+-------+");
    println!("    a b c   d e f   g h i");
}
