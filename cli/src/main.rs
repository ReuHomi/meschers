#![forbid(unsafe_code)]
use clap::{Parser, Subcommand, ValueEnum};
use mescher::{
    DVec3, Mescher, Smooth, from_obj, penrose,
    render::{View, normalize},
    torus,
};
use std::{fs, io::Write, path::PathBuf, process::ExitCode};

#[derive(Parser)]
#[command(
    version,
    about = "Process impossible objects on the CPU",
    after_help = "INPUT is penrose, torus, a triangle OBJ, or mescher JSON. Vertex indices start at zero."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Measure closedness and test global integrability.
    Inspect {
        input: String,
        #[arg(long, default_value_t = 1e-9)]
        epsilon: f64,
    },
    /// Import a cut OBJ or preset and save a closed depth form.
    Project {
        input: String,
        #[arg(short, long)]
        output: PathBuf,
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
        #[arg(long, value_enum)]
        field: Option<Field>,
        #[arg(long, default_value_t = 0)]
        source: usize,
        #[arg(long)]
        time: Option<f64>,
    },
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
fn load(input: &str) -> ResultBox<Mescher> {
    Ok(match input {
        "penrose" => penrose()?,
        "torus" => torus()?,
        path if path.to_ascii_lowercase().ends_with(".obj") => {
            from_obj(&fs::read_to_string(path)?)?
        }
        path => Mescher::from_json(&fs::read_to_string(path)?)?,
    })
}

fn run() -> ResultBox<()> {
    match Cli::parse().command {
        Command::Inspect { input, epsilon } => {
            if !epsilon.is_finite() || epsilon <= 0. {
                return Err("epsilon must be finite and positive".into());
            }
            let m = load(&input)?;
            let h = m.hodge()?;
            println!(
                "vertices={} edges={} faces={} depth_arcs={}",
                m.xy().len(),
                m.edges().len(),
                m.faces().len(),
                m.dag().arcs().len()
            );
            println!(
                "closedness_inf={:.12e}\nharmonic_l2={:.12e}\nstatus={}",
                m.residual(),
                h.norm(),
                if h.possible(epsilon) {
                    "possible"
                } else {
                    "impossible"
                }
            );
        }
        Command::Project { input, output } => fs::write(output, load(&input)?.to_json()?)?,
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
            println!(
                "fixed_metric_harmonic_l2_before={:.12e}\nfixed_metric_harmonic_l2_after={:.12e}",
                op.decompose(m.zeta())?.norm(),
                op.decompose(result.zeta())?.norm()
            );
            fs::write(output, result.to_json()?)?;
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
            fs::write(output, m.to_json()?)?;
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
            let mut file = std::io::BufWriter::new(fs::File::create(output)?);
            writeln!(file, "vertex,distance,heat")?;
            for (i, value) in d.iter().enumerate() {
                writeln!(file, "{i},{value},{}", u[i])?
            }
            file.flush()?;
        }
        Command::Render {
            input,
            output,
            size,
            light,
            wire,
            field,
            source,
            time,
        } => {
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
            let view = View {
                size,
                light,
                wire,
                field: values.as_deref(),
            };
            match output.extension().and_then(|s| s.to_str()) {
                Some("png") => {
                    let mut bytes = vec![];
                    view.png(&m, &mut bytes)?;
                    fs::write(output, bytes)?
                }
                Some("svg") => fs::write(output, view.svg(&m)?)?,
                _ => return Err("expected a .png or .svg output path".into()),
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
