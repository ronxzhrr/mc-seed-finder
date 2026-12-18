use super::Windows;
use std::sync::Mutex;

#[test]
fn shortlist_then_rerank() {
    // Nine candidates. The far corner scores highest, followed by a tie
    // for five places. The last of those five wins the exact count.
    let windows = Windows {
        center: [8, 8],
        radius: 23,
        size: 16,
        top: 2,
    };
    let measured = Mutex::new(Vec::new());
    let hits = windows.scan(
        |x, z| u32::from((x, z) == (16, 16)),
        || (),
        |_, x, z, coarse| {
            measured.lock().unwrap().push((x, z));
            (u32::from((x, z) == (16, 0)), (x, z, coarse))
        },
    );
    let mut measured = measured.into_inner().unwrap();
    measured.sort_unstable();
    assert_eq!(
        measured,
        [(-16, 0), (0, -16), (0, 0), (0, 16), (16, 0), (16, 16)]
    );
    assert_eq!(hits, [(16, 0, 0), (0, 0, 0)]);
}

#[test]
fn closed_radius_and_border() {
    let windows = Windows {
        center: [-30_000_000, 30_000_000],
        radius: 40,
        size: 16,
        top: 10,
    };
    let hits = windows.scan(|_, _| 0, || (), |_, x, z, _| (0, (x, z)));
    assert_eq!(
        hits,
        [
            (-30_000_000, 29_999_984),
            (-30_000_000, 29_999_968),
            (-29_999_984, 29_999_984),
            (-29_999_984, 29_999_968),
        ]
    );

    let windows = Windows {
        center: [-8, -8],
        radius: 16,
        ..windows
    };
    let hits = windows.scan(|_, _| 0, || (), |_, x, z, _| (0, (x, z)));
    assert_eq!(
        hits,
        [(-16, -16), (-32, -16), (-16, -32), (-16, 0), (0, -16)]
    );
}
