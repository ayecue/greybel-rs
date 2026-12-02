use greybel_terminal_extension::Line;

pub fn trace_reference_line(line: Line) -> Vec<(i32, i32)> {
    let mut points = Vec::new();
    let mut x = line.x0;
    let mut y = line.y0;
    let dx = (i64::from(line.x1) - i64::from(line.x0)).abs();
    let dy = (i64::from(line.y1) - i64::from(line.y0)).abs();
    let step_x = match line.x0.cmp(&line.x1) {
        std::cmp::Ordering::Less => 1,
        std::cmp::Ordering::Greater => -1,
        std::cmp::Ordering::Equal => 0,
    };
    let step_y = match line.y0.cmp(&line.y1) {
        std::cmp::Ordering::Less => 1,
        std::cmp::Ordering::Greater => -1,
        std::cmp::Ordering::Equal => 0,
    };

    if dx >= dy {
        let mut error = dx / 2;

        loop {
            points.push((x, y));
            if x == line.x1 {
                break;
            }

            x += step_x;
            error -= dy;
            if error < 0 {
                y += step_y;
                error += dx;
            }
        }
    } else {
        let mut error = dy / 2;

        loop {
            points.push((x, y));
            if y == line.y1 {
                break;
            }

            y += step_y;
            error -= dx;
            if error < 0 {
                x += step_x;
                error += dy;
            }
        }
    }

    points
}
