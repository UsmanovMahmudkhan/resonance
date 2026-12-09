use criterion::{Criterion, criterion_group, criterion_main};
use resonance_dsp::{
    analyzer::{Analyzer, FftSize},
    demo::afterimage,
};
use std::hint::black_box;

fn analyze(criterion: &mut Criterion) {
    let pcm = afterimage(48_000);
    let mut group = criterion.benchmark_group("hann_fft_features");
    for size in [FftSize::Small, FftSize::Medium, FftSize::Large] {
        let mut analyzer = Analyzer::new(size, 48_000.0);
        let n = size.samples();
        let mut offset = 0;
        group.bench_function(n.to_string(), |bench| {
            bench.iter(|| {
                let result = analyzer.analyze(black_box(&pcm[offset..offset + n]), 1.0 / 60.0);
                offset = (offset + 480) % (pcm.len() - n);
                black_box(result.rms);
            })
        });
    }
    group.finish();
}

criterion_group!(benches, analyze);
criterion_main!(benches);
