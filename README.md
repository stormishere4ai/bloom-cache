# bloom-cache

Location-first cache. Bloom filter holds locations in RAM, data stays on disk until called, load-use-evict, refresh location. Built to replace OS hoard-and-predict caching.

## What this is

Linux caching does the opposite of the Unix philosophy.

Unix said: do one thing, do it well.

Linux caching tries to do everything at once: hoard data in RAM "just in case," predict what you'll need next, prefetch 10 things to get 1, compress, swap, scan LRU lists, wake up daemons to manage the mess. All of it taxing CPU and RAM all the time, for a prediction that is usually wrong.

`bloom-cache` does one thing, and does it well: **memory management.**

- Locations stay in RAM / refreshed in RAM
- Data is loaded once when needed, checked, used, then evicted
- Location is refreshed to sit in RAM
- RAM is treated like HDD scratch — not storage
- CPU is idle until called

No hoarding. No predicting. No guessing.

## How it works

1. **Know where it is:** Bloom filter holds only file locations, not file data.
2. **Brief hit:** Hash the location, check Bloom — "okay, I know where it is and what to do when I receive it."
3. **Load-use-evict:** Expand that location into RAM scratch, compute, close, evict, refresh location.
4. **CPU is done til called:** No background cache manager, no LRU scanning, no eviction daemon. Idle.

Locations can live on a dedicated partition — for example, the partition that used to be swap — and be loaded into RAM in their current state. That partition stores locations, not actual RAM swap.

## Why it's faster

It's not faster because hashes are magic. It's faster because it removes work.

Linux pays CPU all the time to babysit data you're not using. Bloom-cache pays one brief lookup, then stops.

- **CPU back:** No LRU scanning, no readahead guessing, no swap churn.
- **RAM back:** RAM stays empty except kernel + locations + the one block you're working on. When you need RAM, it's there.
- **Disk back:** Every disk read is a real read — "I called this location" — not a guess read that gets thrown away.
- **No swap death:** RAM never fills with hoard, so it never thrashes into swap to make room.

With 1 or 2 items, it's slightly slower — brief hash / lookup overhead. With more stored, it gains performance. It was designed for a much larger environment: weights + Bayesian relevant context, 700-800 files in RAM as locations to call, compute, manage, evict when done, refresh location. At that scale it becomes a speed demon.

## What happens when it evicts wrong

In bloom-cache, "evicted" doesn't mean "lost." It just means data out, location still in RAM.

Reload is instant:
1. Hash location
2. Check Bloom — yep, know where it is
3. Go straight to that offset on disk
4. Load that one block, compute

In Linux, eviction means rebuilding the whole map: page fault, walk page tables, check page cache, check swap, find a free page, evict something else first, update LRU, update page tables, flush TLB, readahead guess — 25 things to get back the one block it threw away.

## Security: less in RAM / CPU = smaller attack surface

In theory, and in practice, this lowers attack surface a lot. HDD is more secure than RAM / CPU in this setup because less is kept in RAM and CPU.

- **In RAM, always:** kernel + locations. Not data.
- **In RAM, briefly:** one block, while it's being computed. Then evicted.
- **On disk, the rest of the time:** actual data at rest, not in CPU caches, not being speculated on.

If someone dumps RAM, they get locations, not data. They would still need to navigate to the drive / partition to grab it.

And the pieces mean nothing because nothing is ever loaded monolithically. Linux loads whole files, whole models, whole conversations into RAM — dump it and you get the whole thing. Bloom-cache never assembles the whole thing in RAM. It loads one piece, computes, evicts. One fragment alone, with no order and no context, is useless.

That's defense in depth built into the cache itself:
1. Almost nothing lives in RAM
2. Locations live on a separate partition
3. Nothing is ever loaded monolithically

## Status

Untested in a real-world environment. It works in small tests, but bugs will remain hidden until it's put in a real-world environment at scale — false positives, interrupted reads, moved files, concurrent calls, partial reads, refresh races. That's normal. Those are implementation bugs to find by running it, not design flaws.

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
bloom-cache = { git = "https://github.com/stormishere4ai/bloom-cache" }

# Or if local:
# bloom-cache = { path = "../bloom-cache" }
