# bloom-cache
Location-first cache. Bloom filter holds locations in RAM, data stays on disk until called, load-use-evict, refresh location. Built to replace OS hoard-and-predict caching.
# bloom-cache

A Rust crate implementing a **Bloom filter-based file cache** for on-demand RAM loading.

## Overview

`bloom-cache` conserves RAM by storing only **file locations** in a probabilistic Bloom filter, while keeping the actual file data in a `HashMap` only when actively needed.

### Key Features
- **Bloom Filter Tracking**: Efficiently tracks file locations with minimal memory overhead.
- **On-Demand Loading**: Files are loaded from disk to RAM only when requested.
- **Load-Use-Evict**: Automatic RAM cleanup after computation using `get_and_use`.
- **RAM Conservation**: Files are evicted from RAM when done, keeping only locations in the Bloom filter.

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
bloom-cache = { git = "[https://github.com/your-username/bloom-cache](https://github.com/stormishere4ai/bloom-cache/)" }
# Or if local:
# bloom-cache = { path = "../bloom-cache" }
```

## Usage

### 1. Initialize the Cache
```rust
use bloom_cache::BloomCache;

// expected_items: Number of unique file locations you expect to track.
// false_positive_rate: Desired false positive rate (e.g., 0.01 for 1%).
let mut cache = BloomCache::new(1000, 0.01);
```

### 2. Register File Locations
Before a file can be loaded, its location must be registered in the Bloom filter.
```rust
// Simulating a directory scan or manifest
cache.bloom.add("/path/to/file1.txt");
cache.bloom.add("/path/to/file2.bin");
```

### 3. On-Demand Loading (`get`)
```rust
if let Some(data) = cache.get("/path/to/file1.txt") {
    // File is now in RAM. Use `data` (Vec<u8>).
    println!("Loaded {} bytes", data.len());
} else {
    // File is not in the Bloom filter or cannot be loaded.
}
```

### 4. Load-Use-Evict Flow (`get_and_use`)
This method implements the **load-use-evict** pattern you requested. It automatically evicts the file from RAM when the computation is done.

```rust
let result = cache.get_and_use("/path/to/file1.txt", |data| {
    // 1. File is loaded to RAM.
    // 2. `data` is passed to this closure for CPU computation.
    // 3. When this closure returns, the file is **automatically evicted** from RAM.
    
    // Example: Compute checksum
    let checksum = data.iter().sum::<u8>();
    checksum
}).unwrap();

println!("Checksum: {}", result);
```

### 5. Manual Eviction
```rust
// Remove from RAM, but keep location in Bloom filter
cache.evict("/path/to/file1.txt");
```

## Troubleshooting

### 1. Tests Falsely Passed
If `cargo test` passes but the cache behaves unexpectedly:

- **Bloom Filter False Positives**:
  - The Bloom filter is **probabilistic**. It may return `true` for a location that was never added.
  - **Fix**: Always check if the file actually exists on disk before processing.
  - **Tuning**: Increase `expected_items` or decrease `false_positive_rate` in `BloomCache::new()` to reduce false positives.

- **Path Issues**:
  - Ensure file paths are absolute or correctly relative to the working directory.
  - **Fix**: Use `std::fs::canonicalize()` to resolve paths before adding to the cache.

- **Permission Errors**:
  - If `get()` returns `None` unexpectedly, check file permissions.
  - **Fix**: Ensure the process has read access to the file.

### 2. Memory Leaks
- If RAM usage grows unexpectedly, ensure you are calling `evict()` or using `get_and_use()`.
- The `HashMap` only shrinks when `evict()` is called. `clear()` removes all entries.

### 3. Bloom Filter Sizing
- If `expected_items` is too low, the Bloom filter will saturate, leading to a high false positive rate.
- **Rule of Thumb**: Set `expected_items` to 1.5x your expected unique file count.

## Example Project

See the `tests/` directory in the source code for a complete working example.

```bash
cd bloom-cache
cargo test
```
