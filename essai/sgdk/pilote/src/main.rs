//! Driver of the throwaway call bench "Rust -> SGDK", step A of `docs/research/plan-essai-sgdk.md`.
//!
//! One ROM per side, same `main.c`: the C one links `c_side.c`, the Rust one `libbanc.a` (rustc, opt, pinned llc, as
//! `cargo xtask core68k`). Both run in BlastEm, without a screen; the driver then compares the noted values, all the
//! video memory, the colours and the registers, and reads the durations.

mod chain;
mod control;
// Client of the GDB protocol of BlastEm, shared with `cargo xtask`.
#[path = "../../../../tools/xtask/src/gdb.rs"]
#[allow(dead_code)]
mod gdb;
#[path = "../../banc/src/names.rs"]
mod names;
mod play;
// By path and not as a dependency: the copy of the sources made by `contre-epreuve` holds this workspace only.
#[path = "../../../../tools/scan68k/src/lib.rs"]
mod scan68k;

use chain::Chain;
use play::Run;
use std::process::ExitCode;

const USAGE: &str = "usage (depuis la racine du dépôt) :
  cargo run --release --manifest-path essai/sgdk/Cargo.toml -p pilote -- [--provisoire] COMMANDE
    generer         déclarations Rust des ressources et contrôle des signatures (à lancer avant clippy)
    verifier        contrôle, ROM C et Rust, comparaison, mesures
    contre-epreuve  fautes volontaires dans une copie des sources : chacune doit être vue
    captures        3 captures par ROM (scripts/run_rom.sh), les 6 identiques ; après verifier
  --provisoire : accepte un llc dont LLVM_COMMIT diffère de tools/llvm-commit ; le résultat ne conclut rien
  environnement : REF_DIR (défaut out/ref), LLC, BLASTEM";

/// Voluntary error: replacements in the sources, then what each control must answer (`true`: error seen).
struct Fault {
    name: &'static str,
    edits: &'static [(&'static str, &'static str, &'static str)],
    seen_by_control: bool,
    seen_by_run: bool,
}

const FFI: &str = "sgdk-sys/src/ffi.rs";
const SYS: &str = "sgdk-sys/src/lib.rs";

const FAULTS: [Fault; 5] = [
    Fault {
        name: "argument u16 déclaré u8 (VDP_setTileMapXY, tile)",
        edits: &[
            (
                FFI,
                "VDP_setTileMapXY(plane: VDPPlane, tile: u16",
                "VDP_setTileMapXY(plane: VDPPlane, tile: u8",
            ),
            (
                SYS,
                "VDP_setTileMapXY(plane, tile,",
                "VDP_setTileMapXY(plane, tile as u8,",
            ),
        ],
        seen_by_control: true,
        seen_by_run: true,
    },
    Fault {
        // The slot of an argument is 4 bytes wide whatever its type: only the control can see this one.
        name: "argument u16 déclaré u32 (VDP_setTileMapXY, tile)",
        edits: &[
            (
                FFI,
                "VDP_setTileMapXY(plane: VDPPlane, tile: u16",
                "VDP_setTileMapXY(plane: VDPPlane, tile: u32",
            ),
            (
                SYS,
                "VDP_setTileMapXY(plane, tile,",
                "VDP_setTileMapXY(plane, tile as u32,",
            ),
        ],
        seen_by_control: true,
        seen_by_run: false,
    },
    Fault {
        name: "arguments x et y inversés (VDP_setTileMapEx)",
        edits: &[(SYS, "from.0, from.1, size.0", "from.1, from.0, size.0")],
        seen_by_control: false,
        seen_by_run: true,
    },
    Fault {
        name: "adresse rendue déclarée pointeur (bench_c_pointer)",
        edits: &[
            (
                "banc/src/c_api.rs",
                "(i: u16) -> AddrU16",
                "(i: u16) -> *const u16",
            ),
            (
                "banc/src/lib.rs",
                "bench_c_pointer(i) as usize as *const u16",
                "bench_c_pointer(i)",
            ),
        ],
        seen_by_control: true,
        seen_by_run: true,
    },
    Fault {
        name: "champs numTile et compression inversés (TileSet)",
        edits: &[(
            FFI,
            "pub(crate) compression: u16,\n    pub(crate) numTile: u16,",
            "pub(crate) numTile: u16,\n    pub(crate) compression: u16,",
        )],
        seen_by_control: true,
        seen_by_run: true,
    },
];

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let provisional = args.iter().any(|a| a == "--provisoire");
    args.retain(|a| a != "--provisoire");
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["generer"] => Chain::new(false).and_then(|c| c.generate(&c.sources)),
        ["verifier"] => Chain::new(provisional).and_then(|c| verify(&c)),
        ["contre-epreuve"] => Chain::new(provisional).and_then(|c| faults(&c)),
        ["captures"] => Chain::new(provisional).and_then(|c| c.captures()),
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("pilote : {e}");
            ExitCode::from(2)
        }
    }
}

fn verdict(chain: &Chain, ok: bool) -> bool {
    println!(
        "VERDICT{} : {}",
        if chain.provisional {
            " PROVISOIRE (llc différent de tools/llvm-commit)"
        } else {
            ""
        },
        if ok { "VERT" } else { "ROUGE" }
    );
    ok
}

fn line(ok: bool, text: String) -> bool {
    println!("{}  {text}", if ok { "OK    " } else { "ÉCHEC " });
    ok
}

fn verify(chain: &Chain) -> Result<bool, String> {
    if !chain.generate(&chain.sources)? {
        return Ok(verdict(chain, false));
    }
    let mut ok = line(true, "signatures et disposition conformes à SGDK".into());
    let c = chain.rom("c", None)?;
    let object = chain.library(&chain.sources)?;
    ok &= line(object.scan, "scan68k sur l'objet Rust".into());
    ok &= line(
        object.pc16 == 0,
        format!("relocations R_68K_PC16 : {}", object.pc16),
    );
    println!("        symboles externes : {}", object.undefined.join(" "));
    ok &= line(
        object.builtins.is_empty(),
        format!(
            "symboles de compiler_builtins définis dans l'objet : {}",
            object.builtins.len()
        ),
    );
    let rust = chain.rom("rust", Some(&object.path))?;
    let ram = rust.ram as i64 - c.ram as i64;
    ok &= line(ram <= 64, format!("RAM statique, Rust - C : {ram} octets"));
    println!(
        "        code (_etext), Rust - C : {} octets",
        rust.text as i64 - c.text as i64
    );

    let run_c = play::run(chain, &c.path)?;
    let run_rust = play::run(chain, &rust.path)?;
    let differences = play::compare(&run_c, &run_rust);
    for d in &differences {
        println!("        {d}");
    }
    ok &= line(
        differences.is_empty(),
        format!(
            "{} valeurs, mémoire vidéo ({} octets), couleurs et registres : {} écart(s)",
            run_c.values.len(),
            run_c.video.len(),
            differences.len()
        ),
    );
    for (i, (name, _)) in names::VALUES.iter().enumerate() {
        println!(
            "        {name} : C {:#x}, Rust {:#x}",
            run_c.values[i], run_rust.values[i]
        );
    }
    let ratio = |f: fn(&Run) -> u32| f(&run_rust) as f64 * 100.0 / f(&run_c) as f64;
    let draw = ratio(|r| r.draw);
    ok &= line(
        draw <= 125.0,
        format!(
            "100 bench_draw : C {} subticks, Rust {}, soit {draw:.1} % (critère 125 %)",
            run_c.draw, run_rust.draw
        ),
    );
    println!(
        "        11 200 VDP_setTileMapXY seuls (hors critère) : C {}, Rust {}, soit {:.1} %",
        run_c.cells,
        run_rust.cells,
        ratio(|r| r.cells)
    );
    Ok(verdict(chain, ok))
}

fn faults(chain: &Chain) -> Result<bool, String> {
    let reference = play::run(chain, &chain.rom("c", None)?.path)?;
    // A fault is seen if it adds to the differences of the untouched sources, which there may be.
    if !chain.generate(&chain.sources)? {
        return Err("les sources sans faute ne passent pas le contrôle".into());
    }
    let object = chain.library(&chain.sources)?;
    let healthy = play::run(chain, &chain.rom("rust", Some(&object.path))?.path)?;
    let healthy = play::compare(&reference, &healthy);
    println!("        sans faute : {} écart(s)", healthy.len());
    let mut ok = true;
    for fault in &FAULTS {
        let copy = chain.faulty_copy(fault.edits)?;
        let control = !chain.generate(&copy)?;
        // The control is bypassed on purpose: the layout assertions of Rust would stop the build too.
        chain.clear_layout()?;
        let object = chain.library(&copy)?;
        let rom = chain.rom("faute", Some(&object.path))?;
        let mut differences = match play::run(chain, &rom.path) {
            Ok(run) => play::compare(&reference, &run),
            Err(e) => vec![e],
        };
        differences.retain(|d| !healthy.contains(d));
        let run = !differences.is_empty();
        let seen = |b: bool| if b { "vue" } else { "non vue" };
        ok &= line(
            control == fault.seen_by_control && run == fault.seen_by_run,
            format!(
                "{} : contrôle {} (attendu {}), exécution {} (attendu {})",
                fault.name,
                seen(control),
                seen(fault.seen_by_control),
                seen(run),
                seen(fault.seen_by_run)
            ),
        );
        for d in differences.iter().take(3) {
            println!("        {d}");
        }
    }
    // Leaves the generated files of the real sources.
    ok &= chain.generate(&chain.sources)?;
    Ok(verdict(chain, ok))
}
