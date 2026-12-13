use std::{
    io::stdin,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc,
    },
    thread,
};

use crate::{
    bitboard::GetBit, board::{ERR_MOV, transform_move}, engine::{EVAL_MATE, EVAL_PRE_MATE, Engine, EngineOutput, PLY_LIMIT}, eval::{HCEval, HCWeights, eval_failtest}, uci::print_board,
};

/// Entirely vibe-coded function based on previous implementation and uci.rs
/// 
/// Now the thread actually CAN be stopped
/// 
/// I guess I still will redo this later, I need some analyzing tool with ponder... (not currently implemented)
pub fn user_loop() -> bool {
    let (tx, rx) = channel::<String>();
    let abort = Arc::new(AtomicBool::new(true));
    let ponder = Arc::new(AtomicBool::new(false));

    let worker_abort = Arc::clone(&abort);
    let worker_ponder = Arc::clone(&ponder);
    let worker = thread::spawn(move || {
        let mut engine = Engine::default();
        engine.abort = worker_abort;
        engine.ponder = worker_ponder;

        let eval = HCEval::compile(&HCWeights::default());
        if eval_failtest(&eval, false) {
            println!("# Eval does NOT pass the tests, something is broken.");
        }

        user_box(&mut engine, &eval, rx);
    });

    listen(&tx, abort, ponder);
    let _ = worker.join();
    true
}

/// Read input independently of the search worker.
fn listen(tx: &Sender<String>, abort: Arc<AtomicBool>, ponder: Arc<AtomicBool>) {
    loop {
        let mut input = String::new();
        match stdin().read_line(&mut input) {
            Ok(0) => {
                // EOF: shut the worker down instead of spinning forever.
                abort.store(true, Ordering::Relaxed);
                ponder.store(false, Ordering::Relaxed);
                let _ = tx.send("quit".to_string());
                return;
            }
            Ok(_) => {}
            Err(_) => continue,
        }

        let first = input
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if first.is_empty() {
            continue;
        }

        // The worker cannot receive a new command while Engine::go is running,
        // but the shared flag lets the search unwind so the queued command can
        // be handled immediately afterwards.
        abort.store(true, Ordering::Relaxed);
        ponder.store(false, Ordering::Relaxed);

        let quit = first == "quit" || first == "exit";
        if tx.send(input).is_err() || quit {
            return;
        }
    }
}

fn user_box(engine: &mut Engine, eval: &HCEval, rx: Receiver<String>) {
    let mut hint_used = false;
    let mut show_movegen = false;
    let mut show_history = true;
    let mut show_ken = true;

    let mut tdswitch = false;
    let mut time: u64 = 1000;
    let mut depth: i8 = 20;
    let mut engineplays = false;
    let mut evm = false;
    let mut auto: u16 = 0b00;
    let mut pending_input: Option<String> = None;

    loop {
        // Print the current position and its optional annotations.
        print_board(&engine.board);
        println!();

        let legals = engine.board.generate_legal_moves();
        let game_ended = engine.board.status < 3;
        if game_ended {
            match engine.board.status {
                0 => println!("Game ended | Victory: X"),
                1 => println!("Game ended | Victory: O"),
                2 => println!("Game ended | Draw"),
                _ => {}
            }
            if auto != 0 {
                auto = 0;
                engineplays = false;
            }
        } else if show_movegen {
            println!("Legal moves: {:81b}", legals);
        }

        if show_ken {
            println!("KEN: {}", engine.board.export_ken());
        }
        if show_history {
            println!("History: {}", engine.board.export_history(1));
        }
        if !hint_used {
            println!("Hint: type \"help\" to see the list of commands.");
            hint_used = true;
        }
        println!();

        loop {
            // Commands typed while a search was running take priority over
            // starting another automatic move.
            let input = if let Some(input) = pending_input.take() {
                input
            } else if auto.get_bit(engine.board.turn as u8) != 0 {
                "go".to_string()
            } else {
                match rx.recv() {
                    Ok(input) => input,
                    Err(_) => return,
                }
            };

            let mut cmd = input
                .split_whitespace()
                .map(|word| word.to_ascii_lowercase())
                .collect::<Vec<String>>();
            if cmd.is_empty() {
                continue;
            }

            // Quick move syntax: a1-i9. Keep "go" as a command.
            let first_bytes = cmd[0].as_bytes();
            if first_bytes.len() == 2 && first_bytes[1] != b'o' {
                let quick_move = cmd[0].clone();
                if cmd.len() > 1 {
                    cmd[1] = quick_move;
                } else {
                    cmd.push(quick_move);
                }
                cmd[0] = "move".to_string();
            }

            match cmd[0].as_str() {
                "move" => {
                    if cmd.len() < 2 {
                        println!("Usage: move a1");
                        continue;
                    }
                    let mov = transform_move(&cmd[1], legals);
                    if mov != ERR_MOV {
                        engine.make_move(mov);
                        break;
                    }
                }
                "undo" => {
                    if auto != 0 {
                        println!("Autoplay disabled.");
                        auto = 0;
                    }
                    let count = match cmd.get(1) {
                        Some(value) => match value.parse::<usize>() {
                            Ok(value) => value,
                            Err(_) => {
                                println!("Invalid undo count: {value}");
                                continue;
                            }
                        },
                        None => 1,
                    };
                    let mut undone = false;
                    for _ in 0..count {
                        if engine.try_undo() {
                            undone = true;
                        } else {
                            break;
                        }
                    }
                    if !undone {
                        println!("No moves to undo.");
                    }
                    break;
                }
                "history" => {
                    show_history = !show_history;
                    if show_history {
                        println!("Move history will be visible.");
                    } else {
                        println!("Move history will be hidden.");
                    }
                }
                "ken" => {
                    show_ken = !show_ken;
                    if show_ken {
                        println!("KEN will be visible.");
                    } else {
                        println!("KEN will be hidden.");
                    }
                }
                "movegen" => {
                    show_movegen = !show_movegen;
                    if show_movegen {
                        println!("Movegen string will be shown.");
                    } else {
                        println!("Movegen string will remain hidden.");
                    }
                }
                "import" => {
                    if cmd.len() < 2 {
                        println!("Usage: import <ken|move history>");
                        continue;
                    }
                    if cmd[1].contains('-') {
                        let side_to_move = cmd.get(2).map(String::as_str).unwrap_or("-");
                        engine.set_ken(&format!("{} {}", cmd[1], side_to_move));
                    } else {
                        let moves = cmd.iter().skip(1).cloned().collect::<Vec<_>>().join(" ");
                        engine.set_history(&moves);
                    }
                    println!("Import successful.");
                    break;
                }
                "export" => {
                    println!("KEN: {}", engine.board.export_ken());
                    println!("PGN: {}", engine.board.export_history(1));
                    if cmd.len() > 1 {
                        println!("locals[0]: {:128b}", engine.board.locals[0]);
                        println!("locals[1]: {:128b}", engine.board.locals[1]);
                        println!("global[0]: {:16b}", engine.board.global[0]);
                        println!("global[1]: {:16b}", engine.board.global[1]);
                        println!("global[2]: {:16b}", engine.board.global[2]);
                        println!("lwbits:    {:128b}", engine.board.lwbits);
                        println!("turn:      {}", engine.board.turn);
                        println!("status:    {}", engine.board.status);
                    }
                }
                "reload" => break,
                "clear" => {
                    engine.clear(false);
                    break;
                }
                "quit" | "exit" => return,
                "stop" => {
                    // The listener has already raised Engine::abort. Stop also
                    // cancels autoplay so it does not immediately start again.
                    auto = 0;
                    engineplays = false;
                    println!("Search stopped.");
                    break;
                }
                "help" => {
                    if cmd
                        .get(1)
                        .map(|arg| arg.contains("engine") || arg == "2")
                        .unwrap_or(false)
                    {
                        println!("List of engine commands:");
                        println!("___");
                        println!("go             - evaluate position for the set time or depth (same as \"eval\")");
                        println!("time 1000      - set the amount of time for engine to ponder in ms");
                        println!("                 time and depth are mutually exclusive, one cancels another");
                        println!("depth 5        - set the depth for engine to go for");
                        println!("                 avoid very high depths; search cost grows rapidly");
                        println!("                 depth X searches X full moves (two plies per move)");
                        println!("                 \"depth 0\" shows the static evaluation of the current position");
                        println!();
                        println!("engineplays    - make engine automatically play the best move after thinking");
                        println!("auto x         - play auto for X");
                        println!("auto o         - play auto for O");
                        println!("auto d         - autoplay for both sides");
                        println!("auto           - cancel autoplay");
                        println!();
                        println!("post           - hide/show engine search output");
                        println!("evm            - switch between engine score and the percentage display");
                        println!("stop           - interrupt the current search");
                        println!("___");
                    } else {
                        println!("List of commands:");
                        println!("___");
                        println!("a1             - make move (a1-i9), short and convenient form!");
                        println!("move a1        - make move (a1-i9)");
                        println!("undo           - undo last move");
                        println!("undo x         - undo x last moves");
                        println!();
                        println!("help engine    - help page on engine commands");
                        println!();
                        println!("import <ken>   - import position from KEN");
                        println!("import <moves> - import position from move history");
                        println!("export         - export position");
                        println!("export d       - export position with debug information");
                        println!();
                        println!("history        - hide/show move history after each move");
                        println!("ken            - hide/show Kochergin-Efimov Notation after each move");
                        println!("movegen        - show/hide movegen string after each move");
                        println!();
                        println!("reload         - show board again");
                        println!("clear          - clear board");
                        println!("quit           - shut down the application");
                        println!("___");
                    }
                },
                "version" => {
                    println!("Vale v{}", env!("CARGO_PKG_VERSION"));
                }
                "time" => {
                    match cmd.get(1).and_then(|value| value.parse::<u64>().ok()) {
                        Some(value) => {
                            time = value;
                            tdswitch = false;
                        }
                        None => println!("Usage: time <milliseconds>"),
                    }
                }
                "depth" => {
                    match cmd.get(1).and_then(|value| value.parse::<usize>().ok()) {
                        Some(value) => {
                            // Engine::go takes a ply target and advances by 2.
                            depth = (value.min(PLY_LIMIT / 2) * 2) as i8;
                            tdswitch = true;
                        }
                        None => println!("Usage: depth <plies-in-moves>"),
                    }
                }
                "post" => {
                    engine.do_post = !engine.do_post;
                    if engine.do_post {
                        println!("Engine eval and best line will be visible.");
                    } else {
                        println!("Engine eval and best line will be hidden.");
                    }
                }
                "evm" => {
                    evm = !evm;
                    if evm {
                        println!("Engine score will be shown in its numeric form.");
                    } else {
                        println!("Engine score will be shown as a percentage.");
                    }
                }
                "go" | "eval" => {
                    if tdswitch && depth == 0 {
                        let value = eval.eval(&engine.board);
                        if evm {
                            println!("Eval: {}", value);
                        } else {
                            println!("Eval: {}", format_eval(value));
                        }
                    } else {
                        let (time_limit, depth_limit) = if tdswitch {
                            (u64::MAX, depth)
                        } else {
                            (time.saturating_sub(3).max(1), PLY_LIMIT as i8)
                        };

                        engine.ponder.store(false, Ordering::Relaxed);
                        let output = engine.go(eval, time_limit, depth_limit, 0);

                        println!("Best move: {}", output.bestmove);
                        if engine.do_post {
                            if evm {
                                println!("Score: {} {}", output.score_type, output.score_value);
                            } else {
                                println!("Score: {}", format_engine_score(&output));
                            }
                        }

                        // If a command arrived during the search, handle it
                        // before applying an automatic engine move.
                        if let Ok(queued) = rx.try_recv() {
                            pending_input = Some(queued);
                        } else if engineplays && output.mov <= 80 {
                            engine.make_move(output.mov);
                            break;
                        }
                    }
                }
                "engineplays" => {
                    engineplays = !engineplays;
                    if engineplays {
                        println!("Engine will play the move after thinking.");
                    } else {
                        println!("Engine won't play the move after thinking.");
                    }
                }
                "auto" => {
                    if cmd.len() > 1 {
                        let mut correct = true;
                        if cmd[1].contains('x') {
                            println!("Autoplay set for X");
                            auto = 0b01;
                        } else if cmd[1].contains('o') {
                            println!("Autoplay set for O");
                            auto = 0b10;
                        } else if cmd[1].contains('d') {
                            println!("Autoplay set for both sides! Wait for the game end.");
                            auto = 0b11;
                        } else {
                            correct = false;
                        }
                        if correct {
                            if !engineplays {
                                println!("Engine plays set to true.");
                                engineplays = true;
                            }
                        } else {
                            println!("Wrong argument for autoplay?");
                        }
                    } else {
                        auto = 0b00;
                        println!("Autoplay cancelled.");
                    }
                }
                _ => println!("Unknown command?"),
            }
            println!();
        }
    }
}

/// Match the score presentation used by the original interactive interface.
pub fn format_eval(mut value: i32) -> String {
    if value > EVAL_PRE_MATE {
        let moves_to_mate = 1 + (EVAL_MATE - value) / 2;
        format!("M+{}", moves_to_mate)
    } else if value < -EVAL_PRE_MATE {
        let moves_to_mate = 1 + (EVAL_MATE + value) / 2;
        format!("M-{}", moves_to_mate)
    } else if value == 0 {
        "Draw".to_string()
    } else {
        value = value.clamp(-1_048_576, 1_048_576);
        let percentage = 50.0 + (value as f64 / 20_971.52);
        format!("{:.1}% for X", percentage)
    }
}

fn format_engine_score(output: &EngineOutput) -> String {
    if output.score_type == "mate" {
        if output.score_value >= 0 {
            format!("M+{}", output.score_value)
        } else {
            format!("M{}", output.score_value)
        }
    } else {
        // EngineOutput exposes the UCI-scaled score (raw HCEval units / 4194.304).
        let raw_score = (output.score_value as f64 * 4194.304) as i32;
        format_eval(raw_score)
    }
}
