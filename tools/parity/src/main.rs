//! Visual parity check: how close is an Astra render to a reference capture?
//!
//! ```text
//! parity REFERENCE.png CANDIDATE.png [--tolerance N] [--grid COLSxROWS] [--diff OUT.png]
//!        [--exclude X,Y,W,H]...
//! ```
//!
//! Both images must have the same size. For every pixel the largest per-channel difference
//! is computed (alpha ignored). The report gives the share of pixels within `--tolerance`
//! (default 2 of 255), the mean and maximum difference, and the same figures per cell of a
//! grid, worst cells first, so a regression can be located. `--diff` writes a heatmap:
//! black where the images agree, brighter where they differ, blue where excluded.
//!
//! `--exclude` removes regions from the comparison, for content that is not the
//! framework's to reproduce, such as an embedded 3D view. Exclusions are listed in the
//! report so a result cannot hide them.
//!
//! Reference captures of other applications do not belong in this repository; pass their
//! paths. See `docs/hesiod-gui-reference.md`, "Visual parity".

use std::process::ExitCode;

struct Image {
    width: u32,
    height: u32,
    /// RGB, 3 bytes per pixel.
    rgb: Vec<u8>,
}

#[derive(Clone, Copy)]
struct Region {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

impl Region {
    fn contains(&self, x: u32, y: u32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

struct Options {
    reference: String,
    candidate: String,
    tolerance: u8,
    grid: (u32, u32),
    diff: Option<String>,
    exclude: Vec<Region>,
}

#[derive(Default, Clone, Copy)]
struct Stats {
    pixels: u64,
    within: u64,
    sum: u64,
    max: u8,
}

impl Stats {
    fn add(&mut self, d: u8, tolerance: u8) {
        self.pixels += 1;
        self.within += u64::from(d <= tolerance);
        self.sum += u64::from(d);
        self.max = self.max.max(d);
    }

    fn within_percent(&self) -> f64 {
        if self.pixels == 0 {
            100.0
        } else {
            self.within as f64 * 100.0 / self.pixels as f64
        }
    }

    fn mean(&self) -> f64 {
        if self.pixels == 0 {
            0.0
        } else {
            self.sum as f64 / self.pixels as f64
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("parity: {message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<(), String> {
    let options = parse_args()?;
    let reference = load(&options.reference)?;
    let candidate = load(&options.candidate)?;
    if (reference.width, reference.height) != (candidate.width, candidate.height) {
        return Err(format!(
            "size mismatch: reference is {}x{}, candidate is {}x{}",
            reference.width, reference.height, candidate.width, candidate.height
        ));
    }

    let (w, h) = (reference.width, reference.height);
    let (cols, rows) = options.grid;
    let mut total = Stats::default();
    let mut cells = vec![Stats::default(); (cols * rows) as usize];
    let mut heat = vec![0u8; (w * h * 3) as usize];

    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            if options.exclude.iter().any(|r| r.contains(x, y)) {
                heat[i..i + 3].copy_from_slice(&[0, 0, 96]);
                continue;
            }
            let d = (0..3)
                .map(|c| reference.rgb[i + c].abs_diff(candidate.rgb[i + c]))
                .max()
                .unwrap_or(0);
            total.add(d, options.tolerance);
            let cell = (y * rows / h) * cols + (x * cols / w);
            cells[cell as usize].add(d, options.tolerance);
            // Amplify so that small differences are visible.
            let v = d.saturating_mul(4);
            heat[i..i + 3].copy_from_slice(&[v, v, v]);
        }
    }

    println!("reference: {} ({w}x{h})", options.reference);
    println!("candidate: {}", options.candidate);
    for r in &options.exclude {
        println!("excluded:  {},{} {}x{}", r.x, r.y, r.w, r.h);
    }
    println!(
        "overall:   {:.2}% of pixels within ±{}, mean difference {:.2}, max {}",
        total.within_percent(),
        options.tolerance,
        total.mean(),
        total.max
    );

    let mut order: Vec<usize> = (0..cells.len()).filter(|&i| cells[i].pixels > 0).collect();
    order.sort_by(|&a, &b| {
        cells[a]
            .within_percent()
            .total_cmp(&cells[b].within_percent())
    });
    println!("worst cells ({cols}x{rows} grid, x,y in pixels):");
    for &i in order.iter().take(8) {
        let (cx, cy) = (i as u32 % cols, i as u32 / cols);
        let s = cells[i];
        println!(
            "  {:>5},{:<5} {:6.2}% within, mean {:6.2}, max {:3}",
            cx * w / cols,
            cy * h / rows,
            s.within_percent(),
            s.mean(),
            s.max
        );
    }

    if let Some(path) = &options.diff {
        save(path, w, h, &heat)?;
        println!("heatmap:   {path}");
    }
    Ok(())
}

fn parse_args() -> Result<Options, String> {
    let usage = "usage: parity REFERENCE.png CANDIDATE.png [--tolerance N] [--grid COLSxROWS] \
                 [--diff OUT.png] [--exclude X,Y,W,H]...";
    let mut positional = Vec::new();
    let mut options = Options {
        reference: String::new(),
        candidate: String::new(),
        tolerance: 2,
        grid: (8, 6),
        diff: None,
        exclude: Vec::new(),
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--tolerance" => {
                let v = value()?;
                options.tolerance = v.parse().map_err(|_| format!("bad tolerance {v}"))?;
            }
            "--grid" => {
                let v = value()?;
                options.grid = v
                    .split_once('x')
                    .and_then(|(c, r)| Some((c.parse().ok()?, r.parse().ok()?)))
                    .filter(|&(c, r): &(u32, u32)| c > 0 && r > 0)
                    .ok_or_else(|| format!("bad grid {v}"))?;
            }
            "--diff" => options.diff = Some(value()?),
            "--exclude" => {
                let v = value()?;
                let n: Vec<u32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                let [x, y, w, h] = n[..] else {
                    return Err(format!("--exclude expects X,Y,W,H, got {v}"));
                };
                options.exclude.push(Region { x, y, w, h });
            }
            "--help" | "-h" => return Err(usage.into()),
            _ if arg.starts_with("--") => return Err(format!("unknown option {arg}\n{usage}")),
            _ => positional.push(arg),
        }
    }
    let [reference, candidate] =
        <[String; 2]>::try_from(positional).map_err(|_| usage.to_owned())?;
    options.reference = reference;
    options.candidate = candidate;
    Ok(options)
}

fn load(path: &str) -> Result<Image, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("{path}: {e}"))?;
    let mut buf = vec![
        0;
        reader
            .output_buffer_size()
            .ok_or_else(|| format!("{path}: image too large"))?
    ];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("{path}: {e}"))?;
    let channels = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Indexed => return Err(format!("{path}: palette not expanded")),
    };
    let mut rgb = Vec::with_capacity((info.width * info.height * 3) as usize);
    for row in buf[..info.buffer_size()].chunks_exact(info.line_size) {
        for px in row[..(info.width as usize * channels)].chunks_exact(channels) {
            match channels {
                1 | 2 => rgb.extend_from_slice(&[px[0], px[0], px[0]]),
                _ => rgb.extend_from_slice(&px[..3]),
            }
        }
    }
    Ok(Image {
        width: info.width,
        height: info.height,
        rgb,
    })
}

fn save(path: &str, width: u32, height: u32, rgb: &[u8]) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("{path}: {e}"))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut w| w.write_image_data(rgb))
        .map_err(|e| format!("{path}: {e}"))
}
