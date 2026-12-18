use criterion::{criterion_group, criterion_main, Criterion};
use japan_reverse_geocoder::Geocoder;
use std::hint::black_box;

fn bench_geocoder(c: &mut Criterion) {
    let geocoder = Geocoder::new();

    c.bench_function("reverse_geocode (東京駅)", |b| {
        b.iter(|| {
            geocoder
                .reverse_geocode(black_box(35.6812), black_box(139.7671))
                .unwrap()
        })
    });

    c.bench_function("reverse_geocode (郊外)", |b| {
        b.iter(|| {
            geocoder
                .reverse_geocode(black_box(36.5626), black_box(138.5364))
                .unwrap()
        })
    });

    c.bench_function("nearest k=10", |b| {
        b.iter(|| {
            geocoder
                .nearest(black_box(35.6812), black_box(139.7671), black_box(10))
                .unwrap()
        })
    });

    c.bench_function("within_radius 1km", |b| {
        b.iter(|| {
            geocoder
                .within_radius(black_box(35.6812), black_box(139.7671), black_box(1000.0))
                .unwrap()
        })
    });

    c.bench_function("Geocoder::new (データロード)", |b| {
        b.iter(Geocoder::new)
    });
}

criterion_group!(benches, bench_geocoder);
criterion_main!(benches);
