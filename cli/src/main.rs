#![forbid(unsafe_code)]
use clap::{Parser, Subcommand, ValueEnum};
use mescher::{
    DVec3, Mescher, Smooth, from_obj, penrose,
    render::{View, normalize},
    torus,
};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(Parser)]
#[command(
    version,
    about = "Process impossible objects on the CPU",
    after_help = "INPUT is penrose, fourbar, hexagon, stairs, torus, weave, a triangle OBJ, or mescher JSON. Vertex indices start at zero."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Recover conventional 3D geometry as a triangle OBJ.
    Embed {
        input: String,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, value_enum)]
        mode: Mode,
        /// Comma-separated interior edges such as 8-9,9-10,10-11,11-8.
        #[arg(long)]
        seam: Option<String>,
    },
    /// Set the stacking order of two overlapping face groups.
    Layer {
        input: String,
        #[arg(short, long)]
        output: PathBuf,
        /// Comma-separated face IDs or inclusive ranges.
        #[arg(long)]
        back: String,
        #[arg(long)]
        front: String,
    },
    /// Measure closedness and test global integrability.
    Inspect {
        input: String,
        #[arg(long, default_value_t = 1e-9)]
        epsilon: f64,
        /// Include a directed cycle whose integrated depth exceeds epsilon.
        #[arg(long)]
        witness: bool,
        /// Emit a machine-readable report.
        #[arg(long)]
        json: bool,
    },
    /// Import a cut OBJ or preset and save a closed depth form.
    Project {
        input: String,
        #[arg(short, long)]
        output: PathBuf,
        /// Skip projected overlap tests and leave the depth graph empty (OBJ).
        #[arg(long)]
        geometry_only: bool,
        /// Only merge vertices identified by explicit welds (OBJ).
        #[arg(long)]
        no_auto_weld: bool,
    },
    /// Apply implicit smoothing to selected coordinates.
    Smooth {
        input: String,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value_t = 0.05)]
        time: f64,
        #[arg(long)]
        screen: bool,
        #[arg(long)]
        depth: bool,
        #[arg(long,conflicts_with_all=["depth","screen"])]
        both: bool,
    },
    /// Export vertex distances and heat values as CSV.
    Geodesic {
        input: String,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value_t = 0)]
        source: usize,
        #[arg(long)]
        time: Option<f64>,
    },
    /// Split every triangle into four similar triangles.
    Subdivide {
        input: String,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value_t = 1)]
        levels: usize,
    },
    /// Render to a .png or .svg file.
    Render {
        input: String,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value_t = 900)]
        size: u32,
        #[arg(long,allow_hyphen_values=true,default_value="-0.72,0.78,0.55",value_parser=parse_light)]
        light: DVec3,
        #[arg(long)]
        wire: bool,
        /// Interpolate area-weighted vertex normals before lighting.
        #[arg(long)]
        smooth: bool,
        #[arg(long, value_enum)]
        field: Option<Field>,
        #[arg(long, default_value_t = 0)]
        source: usize,
        #[arg(long)]
        time: Option<f64>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Mode {
    Cut,
    Bent,
}
#[derive(Clone, Copy, ValueEnum)]
enum Field {
    Heat,
    Geodesic,
}

fn parse_light(s: &str) -> Result<DVec3, String> {
    let values: Vec<f64> = s
        .split(',')
        .map(|v| v.trim().parse())
        .collect::<Result<_, _>>()
        .map_err(|_| "expected X,Y,Z")?;
    let [x, y, z] = values[..] else {
        return Err("expected X,Y,Z".into());
    };
    DVec3::new(x, y, z)
        .try_normalize()
        .ok_or_else(|| "expected a finite, nonzero light vector".into())
}

type ResultBox<T> = Result<T, Box<dyn std::error::Error>>;

// A reader such as `head` may close stdout early. That must not stop a command
// before it saves its output file. Report every other write error.
fn print_line(line: std::fmt::Arguments) -> io::Result<()> {
    match writeln!(io::stdout().lock(), "{line}") {
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}
macro_rules! say {
    ($($arg:tt)*) => { print_line(format_args!($($arg)*))? };
}

fn read(path: impl AsRef<Path>) -> ResultBox<String> {
    let path = path.as_ref();
    fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()).into())
}
fn write(path: impl AsRef<Path>, data: impl AsRef<[u8]>) -> ResultBox<()> {
    let path = path.as_ref();
    fs::write(path, data).map_err(|e| format!("cannot write {}: {e}", path.display()).into())
}
fn id(s: &str) -> ResultBox<usize> {
    let s = s.trim();
    s.parse()
        .map_err(|_| format!("invalid index \"{s}\"").into())
}
fn load(input: &str) -> ResultBox<Mescher> {
    Ok(match input {
        "penrose" => penrose()?,
        "torus" => torus()?,
        "weave" => mescher::weave()?,
        "fourbar" => mescher::fourbar()?,
        "hexagon" => mescher::hexagon()?,
        "stairs" => mescher::stairs()?,
        path if path.to_ascii_lowercase().ends_with(".obj") => from_obj(&read(path)?)?,
        path => Mescher::from_json(&read(path)?)?,
    })
}

fn run() -> ResultBox<()> {
    match Cli::parse().command {
        Command::Embed {
            input,
            mode,
            output,
            seam,
        } => {
            let m = load(&input)?;
            let mesh = match mode {
                Mode::Bent => {
                    if seam.is_some() {
                        return Err("--seam requires --mode cut".into());
                    }
                    m.bent()?
                }
                Mode::Cut => {
                    let mut edges = vec![];
                    if let Some(s) = seam {
                        for edge in s.split(',') {
                            let (a, b) = edge.split_once('-').ok_or("expected edge a-b")?;
                            edges.push([id(a)?, id(b)?]);
                        }
                    }
                    m.cut(&edges)?
                }
            };
            write(output, mesh.to_obj())?;
            say!(
                "vertices={} faces={} seams={}",
                mesh.vertices.len(),
                mesh.faces.len(),
                mesh.seams.len()
            );
        }
        Command::Layer {
            input,
            output,
            back,
            front,
        } => {
            let m = load(&input)?;
            let group = |s: &str| -> ResultBox<Vec<usize>> {
                let mut ids = vec![];
                for item in s.split(',') {
                    let (a, b) = item.split_once('-').unwrap_or((item, item));
                    let (a, b) = (id(a)?, id(b)?);
                    if a > b || b >= m.faces().len() {
                        return Err("invalid face range".into());
                    }
                    ids.extend(a..=b);
                }
                Ok(ids)
            };
            let out = m.layer(&group(&back)?, &group(&front)?)?;
            write(output, out.to_json()?)?;
        }
        Command::Inspect {
            input,
            epsilon,
            witness,
            json,
        } => {
            if !epsilon.is_finite() || epsilon <= 0. {
                return Err("epsilon must be finite and positive".into());
            }
            let m = load(&input)?;
            let h = m.hodge()?;
            let status = if h.possible(epsilon) {
                "possible"
            } else {
                "impossible"
            };
            let cycle = if witness {
                m.depth_loop(epsilon)?
            } else {
                None
            };
            if json {
                let mut report = serde_json::json!({
                    "vertices":m.xy().len(),"edges":m.edges().len(),"faces":m.faces().len(),
                    "depth_arcs":m.dag().arcs().len(),"closedness_inf":m.residual(),
                    "harmonic_l2":h.norm(),"epsilon":epsilon,"status":status
                });
                if witness {
                    report["witness"] = serde_json::to_value(cycle)?
                }
                say!("{report}");
                return Ok(());
            }
            if let Some(c) = cycle {
                say!("loop={:?} period={:.12e}", c.vertices, c.period)
            }
            say!(
                "vertices={} edges={} faces={} depth_arcs={}",
                m.xy().len(),
                m.edges().len(),
                m.faces().len(),
                m.dag().arcs().len()
            );
            say!(
                "closedness_inf={:.12e}\nharmonic_l2={:.12e}\nstatus={}",
                m.residual(),
                h.norm(),
                status
            );
        }
        Command::Project {
            input,
            output,
            geometry_only,
            no_auto_weld,
        } => {
            let m = if geometry_only || no_auto_weld {
                if !input.to_ascii_lowercase().ends_with(".obj") {
                    return Err("import options require an OBJ file".into());
                }
                mescher::ObjOptions {
                    geometry_only,
                    no_auto_weld,
                }
                .read(&read(input)?)?
            } else {
                load(&input)?
            };
            write(output, m.to_json()?)?
        }
        Command::Smooth {
            input,
            output,
            time,
            screen,
            depth,
            ..
        } => {
            let mode = match (screen, depth) {
                (true, false) => Smooth::Screen,
                (false, true) => Smooth::Depth,
                _ => Smooth::Both,
            };
            let m = load(&input)?;
            let result = m.smooth(mode, time)?;
            let op = m.operators();
            say!(
                "fixed_metric_harmonic_l2_before={:.12e}\nfixed_metric_harmonic_l2_after={:.12e}",
                op.decompose(m.zeta())?.norm(),
                op.decompose(result.zeta())?.norm()
            );
            write(output, result.to_json()?)?;
        }
        Command::Subdivide {
            input,
            output,
            levels,
        } => {
            let mut m = load(&input)?;
            for _ in 0..levels {
                if m.faces().len() > 250_000 {
                    return Err("subdivision would exceed one million faces".into());
                }
                m = m.subdivide()?
            }
            write(output, m.to_json()?)?;
        }
        Command::Geodesic {
            input,
            output,
            source,
            time,
        } => {
            let op = load(&input)?.operators();
            let t = time.unwrap_or(op.mean_edge.powi(2));
            let d = op.geodesic(source, t)?;
            let u = op.heat(source, t)?;
            let mut csv = String::from("vertex,distance,heat\n");
            for (i, (distance, heat)) in d.iter().zip(&u).enumerate() {
                csv += &format!("{i},{distance},{heat}\n")
            }
            write(output, csv)?;
        }
        Command::Render {
            input,
            output,
            size,
            light,
            wire,
            smooth,
            field,
            source,
            time,
        } => {
            // Check the format before any expensive solve.
            let png = match output.extension().and_then(|s| s.to_str()) {
                Some(s) if s.eq_ignore_ascii_case("png") => true,
                Some(s) if s.eq_ignore_ascii_case("svg") => false,
                _ => return Err("expected a .png or .svg output path".into()),
            };
            let m = load(&input)?;
            let values = if let Some(field) = field {
                let op = m.operators();
                let t = time.unwrap_or(op.mean_edge.powi(2));
                Some(normalize(&match field {
                    Field::Heat => op.heat(source, t)?,
                    Field::Geodesic => op.geodesic(source, t)?,
                }))
            } else {
                None
            };
            let shading = if smooth {
                mescher::render::Shading::Smooth
            } else {
                mescher::render::Shading::Flat
            };
            let view = View {
                size,
                light,
                wire,
                field: values.as_deref(),
            };
            if png {
                let mut bytes = vec![];
                view.png_with_shading(&m, shading, &mut bytes)?;
                write(output, bytes)?
            } else {
                write(output, view.svg_with_shading(&m, shading)?)?
            }
        }
    }
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
