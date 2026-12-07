use std::collections::HashMap;
use std::fs;
use std::hash::{Hash, Hasher};

/// A simple Bloom filter implementation.
struct BloomFilter {
    bits: Vec<bool>,
    size: usize,
    k: usize,
}

impl BloomFilter {
    fn new(expected_items: usize, false_positive_rate: f64) -> Self {
        let size = ((-(expected_items as f64) * false_positive_rate.ln()) / (2.0_f64.ln().powi(2))).ceil() as usize;
        let k = ((size as f64 / expected_items as f64) * 2.0_f64.ln()).ceil() as usize;
        BloomFilter {
            bits: vec![false; size],
            size,
            k,
        }
    }

    fn add(&mut self, item: &str) {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        item.hash(&mut hasher);
        let hash = hasher.finish();
        
        for i in 0..self.k {
            let index = ((hash >> (i * 8)) & 0xFF) as usize % self.size;
            self.bits[index] = true;
        }
    }

    fn contains(&self, item: &str) -> bool {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        item.hash(&mut hasher);
        let hash = hasher.finish();
        
        for i in 0..self.k {
            let index = ((hash >> (i * 8)) & 0xFF) as usize % self.size;
            if !self.bits[index] {
                return false;
            }
        }
        true
    }
}

/// A cache that uses a Bloom filter to track file locations.
///
/// - **Bloom Filter**: Stores locations of files that *might* be loaded.
/// - **HashMap**: Stores the actual file data in RAM.
/// - **On-Demand**: Loads files from disk only when requested and present in the Bloom filter.
/// - **Eviction**: Files are evicted from RAM when explicitly removed, but the Bloom filter remains.
pub struct BloomCache {
    /// Tracks locations of files that might be in the cache or have been loaded.
    bloom: BloomFilter,
    /// In-memory storage for file data.
    cache: HashMap<String, Vec<u8>>,
}

impl BloomCache {
    /// Creates a new `BloomCache`.
    ///
    /// - `expected_items`: Expected number of unique file locations.
    /// - `false_positive_rate`: Desired false positive rate (e.g., 0.01 for 1%).
    pub fn new(expected_items: usize, false_positive_rate: f64) -> Self {
        let bloom = BloomFilter::new(expected_items, false_positive_rate);
        BloomCache {
            bloom,
            cache: HashMap::new(),
        }
    }

    /// Checks if a file location *might* be in the cache.
    ///
    /// Returns `true` if the location is present in the Bloom filter.
    /// Returns `false` if the location is definitely not in the cache.
    pub fn contains(&self, location: &str) -> bool {
        self.bloom.contains(location)
    }

    /// Gets the file data for a given location.
    ///
    /// 1. Checks the Bloom filter.
    /// 2. If present, checks the in-memory cache.
    /// 3. If not in cache, loads the file from disk.
    /// 4. Adds the location to the Bloom filter and the data to the cache.
    ///
    /// Returns `Some(Vec<u8>)` if the file is found and loaded.
    /// Returns `None` if the file is not in the Bloom filter or cannot be loaded.
    pub fn get(&mut self, location: &str) -> Option<Vec<u8>> {
        // Check Bloom filter first
        if !self.bloom.contains(location) {
            return None;
        }

        // Check in-memory cache
        if let Some(data) = self.cache.get(location) {
            return Some(data.clone());
        }

        // Load from disk
        match fs::read(location) {
            Ok(data) => {
                // Add to Bloom filter and cache
                self.bloom.add(location);
                self.cache.insert(location.to_string(), data.clone());
                Some(data)
            }
            Err(_) => None,
        }
    }

    /// Puts a file's data into the cache and registers its location in the Bloom filter.
    ///
    /// This is useful for pre-loading files or adding data that wasn't loaded from disk.
    pub fn put(&mut self, location: &str, data: Vec<u8>) {
        self.bloom.add(location);
        self.cache.insert(location.to_string(), data);
    }

    /// Evicts a file from the in-memory cache.
    ///
    /// The location remains in the Bloom filter, so the file can be re-loaded later.
    pub fn evict(&mut self, location: &str) {
        self.cache.remove(location);
    }

    /// Returns the number of items in the in-memory cache.
    pub fn len(&self) -> usize {
        self.cache.len()
    }

    /// Returns `true` if the in-memory cache is empty.
    pub fn is_empty(&self) -> bool {
        self.cache.is_empty()
    }

    /// Clears the in-memory cache.
    ///
    /// The Bloom filter is preserved.
    pub fn clear(&mut self) {
        self.cache.clear();
    }

    /// Loads a file from disk to RAM, uses it, and **evicts** it from RAM when done.
    ///
    /// This implements the "load-use-evict" flow you requested.
    /// 1. Checks Bloom filter.
    /// 2. Loads file to RAM.
    /// 3. Calls `f` with the data.
    /// 4. Evicts the file from RAM automatically when `f` returns.
    ///
    /// Returns `Some(T)` if the file was loaded and `f` succeeded.
    /// Returns `None` if the file is not in the Bloom filter or cannot be loaded.
    pub fn get_and_use<T>(&mut self, location: &str, f: impl FnOnce(&[u8]) -> T) -> Option<T> {
        // Check Bloom filter first
        if !self.bloom.contains(location) {
            return None;
        }

        // Load from disk
        let data = match fs::read(location) {
            Ok(data) => data,
            Err(_) => return None,
        };

        // Add to Bloom filter and cache
        self.bloom.add(location);
        self.cache.insert(location.to_string(), data.clone());

        // Use the data
        let result = f(&data);

        // Evict from RAM when done
        self.evict(location);

        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_new_and_contains() {
        let mut cache = BloomCache::new(100, 0.01);
        assert!(!cache.contains("nonexistent"));
    }

    #[test]
    fn test_put_and_get() {
        let mut cache = BloomCache::new(100, 0.01);
        let data = vec![1, 2, 3, 4, 5];
        let location = "test_file";

        cache.put(location, data.clone());
        assert!(cache.contains(location));
        assert_eq!(cache.get(location), Some(data));
    }

    #[test]
    fn test_evict_and_reload() {
        let mut cache = BloomCache::new(100, 0.01);
        let data = vec![1, 2, 3, 4, 5];
        let location = "test_file";

        cache.put(location, data.clone());
        cache.evict(location);
        assert!(cache.cache.is_empty());
        assert!(cache.contains(location)); // Bloom filter still has it

        // Simulate reload by putting data again
        cache.put(location, data.clone());
        assert_eq!(cache.get(location), Some(data));
    }

    #[test]
    fn test_load_from_disk() {
        let mut cache = BloomCache::new(100, 0.01);
        let mut temp_file = NamedTempFile::new().unwrap();
        let location = temp_file.path().to_str().unwrap().to_string();

        // Write some data to the temp file
        write!(temp_file, "Hello, Bloom Cache!").unwrap();

        // Add location to Bloom filter manually (simulating prior knowledge)
        cache.bloom.add(&location);

        // Get should load from disk
        let data = cache.get(&location).unwrap();
        assert_eq!(data, b"Hello, Bloom Cache!");
    }

    #[test]
    fn test_get_and_use_evicts() {
        let mut cache = BloomCache::new(100, 0.01);
        let mut temp_file = NamedTempFile::new().unwrap();
        let location = temp_file.path().to_str().unwrap().to_string();

        // Write some data to the temp file
        write!(temp_file, "Compute Me!").unwrap();

        // Add location to Bloom filter manually
        cache.bloom.add(&location);

        // Use the file: load -> compute -> evict
        let result = cache.get_and_use(&location, |data| {
            assert_eq!(data, b"Compute Me!");
            "Done"
        }).unwrap();

        assert_eq!(result, "Done");
        assert!(cache.cache.is_empty()); // Evicted automatically
    }
}
