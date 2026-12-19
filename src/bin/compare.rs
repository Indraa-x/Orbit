use image::RgbImage;
fn load(s: &str) -> RgbImage {
    image::open(s).unwrap().into_rgb8()
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|v| v == "--sequence") {
        let (count, x0, y0, w, h) = if args[1] == "category" {
            (299, 20, 34, 1000, 40)
        } else {
            (212, 73, 18, 974, 138)
        };
        let mut total = 0u64;
        let mut peak = 0f64;
        let mut worst = 0;
        let mut close = 0u64;
        for i in 0..count {
            let path = format!("{}{:03}.png", args[1], i);
            let target = load(&format!("{}/{}", args[2], path));
            let test = load(&format!("{}/{}", args[3], path));
            assert_eq!(target.dimensions(), test.dimensions());
            let mut sum = 0u64;
            for y in y0..y0 + h {
                for x in x0..x0 + w {
                    let a = target.get_pixel(x, y).0;
                    let b = test.get_pixel(x, y).0;
                    let errors = [
                        a[0].abs_diff(b[0]),
                        a[1].abs_diff(b[1]),
                        a[2].abs_diff(b[2]),
                    ];
                    sum += errors.iter().map(|n| *n as u64).sum::<u64>();
                    close += errors.iter().all(|v| *v <= 8) as u64;
                }
            }
            let mean = sum as f64 / (w * h * 3) as f64;
            if mean > peak {
                peak = mean;
                worst = i
            }
            total += sum;
        }
        let n = (w * h * count) as f64;
        println!(
            "{} frames={}, MAE={:.5}, worst={:.5}@{}, within_8={:.3}%",
            args[1],
            count,
            total as f64 / (3. * n),
            peak,
            worst,
            100. * close as f64 / n
        );
        return;
    }
    if args.len() < 2 {
        eprintln!("compare reference.png test.png [x,y,width,height]");
        return;
    }
    let img = load(&args[0]);
    if args[1] == "-" {
        for z in &args[2..] {
            let p: Vec<_> = z.split(',').map(|k| k.parse::<i32>().unwrap()).collect();
            for i in 0..*p.get(4).unwrap_or(&1) {
                let x = p[0] + i * p.get(2).unwrap_or(&0);
                let y = p[1] + i * p.get(3).unwrap_or(&0);
                let [r, g, b] = img.get_pixel(x as u32, y as u32).0;
                print!("{r:02x}{g:02x}{b:02x} ");
            }
            println!();
        }
        return;
    }
    let mut regions = vec![[0, 0, img.width(), img.height()]];
    for a in &args[2..] {
        regions.push(
            a.split(',')
                .map(|n| n.parse().unwrap())
                .collect::<Vec<_>>()
                .try_into()
                .unwrap(),
        );
    }
    if args[1].starts_with('+') {
        let target = load(&args[1][1..]);
        for &[x0, y0, w, h] in regions.iter().skip(1) {
            let mut best = (u64::MAX, 0i32, 0i32);
            let mut base = 0;
            for dy in -3..=3 {
                for dx in -3..=3 {
                    let mut e = 0u64;
                    for y in y0..y0 + h {
                        for x in x0..x0 + w {
                            let a = img.get_pixel(x, y).0;
                            let b = target
                                .get_pixel((x as i32 + dx) as u32, (y as i32 + dy) as u32)
                                .0;
                            e += a[1].abs_diff(b[1]) as u64;
                        }
                    }
                    if dx == 0 && dy == 0 {
                        base = e
                    }
                    if e < best.0 {
                        best = (e, dx, dy)
                    }
                }
            }
            print!(
                "{}:{}={:.2}/{:.2} ",
                best.1,
                best.2,
                base as f64 / (w * h) as f64,
                best.0 as f64 / (w * h) as f64
            )
        }
        println!();
        return;
    }
    for f in args[1].split(',') {
        let target = load(f);
        for [x0, y0, w, h] in &regions {
            let mut sum = 0;
            let mut large = 0;
            let mut pix = 0;
            for y in *y0..y0 + h {
                for x in *x0..x0 + w {
                    let a = img.get_pixel(x, y).0;
                    let b = target.get_pixel(x, y).0;
                    let mut high = 0;
                    for j in 0..3 {
                        let v = a[j].abs_diff(b[j]);
                        sum += v as u64;
                        high = high.max(v)
                    }
                    if high > 8 {
                        large += 1
                    }
                    if high > 0 {
                        pix += 1
                    }
                }
            }
            print!("{:.3}/{large}/{pix} ", sum as f64 / (3 * w * h) as f64)
        }
        println!();
    }
}
