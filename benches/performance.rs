use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use nexus::storage::{Chunker, ChunkingStrategy, ContentAddressableStorage, ObjectType};
use tempfile::TempDir;

fn benchmark_chunking(c: &mut Criterion) {
    let mut group = c.benchmark_group("chunking");
    
    for size in [1024, 10240, 102400, 1024000].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            let data = vec![0u8; size];
            let chunker = Chunker::default();
            
            b.iter(|| {
                let cursor = std::io::Cursor::new(&data);
                chunker.chunk(cursor).unwrap()
            });
        });
    }
    
    group.finish();
}

fn benchmark_cas_storage(c: &mut Criterion) {
    let mut group = c.benchmark_group("cas_storage");
    
    for size in [1024, 10240, 102400].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            let data = vec![0u8; size];
            let temp_dir = TempDir::new().unwrap();
            let cas = ContentAddressableStorage::new(temp_dir.path());
            
            b.iter(|| {
                let rt = tokio::runtime::Runtime::new().unwrap();
                rt.block_on(async {
                    cas.store(ObjectType::Blob, &data).await.unwrap()
                })
            });
        });
    }
    
    group.finish();
}

criterion_group!(benches, benchmark_chunking, benchmark_cas_storage);
criterion_main!(benches);
