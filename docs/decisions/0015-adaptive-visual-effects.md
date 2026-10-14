# 0015 — Shared adaptive visual effects

Status: owner-approved architecture; implementation under mandatory qualification.

The original canonical CPU and WebGL2 studies failed their required throughput gates
on software rendering, and the owner's Intel UHD 630 report also failed. Subsequent
owner-approved amendments introduced explicit adaptive preview, bounded source-worker
overlap, cooperative equivalent CPU work and geometry-aware source rasters. Preserve
all failed reports. The final isolated refinement passes two native and two Docker
matrices; this enables full implementation, not a completed application claim.

Use one rendering-package CPU color/tent/alpha implementation for preview and export.
The app owns transport/source workers; media-engine owns native codecs and resource
lifetimes; pure schema/core own effect documents and exact edits. There are no CSS
filters, mandatory GPU service, uploads, new dependency or separate export effect rules.

Schema 3 adds fixed versioned clip slots and cut-centered transition descriptors.
Validate complete old documents before neutral in-memory migration. Preserve exact
source mapping and independent audio evaluation. A snapshot compiles ordered single
or paired instructions; geometry precedes preset/manual color/blur, opacity and fades
precede premultiplied pair compositing, and track order determines the final scene.

Preview selects an explicitly disclosed 540/360/240 short-edge grid. It derives blur
radius and source detail from that grid and canonical geometry. Original-quality stills
and export use original inputs and the full grid. Equality is required at the same
full grid; reduced preview pixels are approximate. Auto's short capacity calibration
does not replace actual sixty-second drops/audio/lifecycle qualification.

Keep one composition operation and one pending replacement per preview worker. Source
lanes own at most one ready, one in-flight and one consumer bitmap. Prepared contexts
validate an immutable snapshot once; subsequent frames refer to its identity. A new
snapshot/tier invalidates that context. Reusing the same original-file/stream/raster
source across clip boundaries remaps exact source time without discarding valid
original decoder caches. A prefetched frame is retained only when its recorded exact
source time matches the new mapping; other deliveries invalidate their generations.
Different simultaneous source
positions retain independent lanes. Every release is counted/checked; diagnostic
history is bounded rather than accumulated and resent on every frame.

Alternating source edges reuse at most the same two native contexts, including idle
contexts. Idle delivery generations invalidate and close ready/consumer frames; reuse
remaps exact source time. Evict idle contexts before creating a third context or
exceeding the existing 16 MiB transfer reservation. Count retained contexts in decoded
cache/transfer diagnostics and dispose all on context release. This avoids repeated
worker/module/decoder startup without adding a worker, cache budget or renderer.
Source/cache identity uses structured tuples so valid opaque IDs containing delimiters
cannot alias another original or frame. Original-grid effect math/output is unchanged.

Processing may skip provably transparent-zero work while retaining the complete
canonical planes and allocation ledger. Blur retains the complete radius-expanded
alpha support and the same complementary sliding boxes/zero extension. Independent
convolution and full-plane comparisons qualify this equivalent optimization; it
does not reduce raster dimensions, blur radius or output quality.

Consequences: slower devices receive explicit lower-detail playback, while exported
dimensions, frame timing, radius and color values remain unchanged. Full-quality export
can be slower than real time. Capability and resource errors are visible. The original
<40 ms audio freshness, <5% actual playback drop, byte-budget, ownership and fidelity
gates remain required. Physical browser/GPU/mobile support needs its own evidence;
cloud software results cannot establish battery, thermal or display/audio guarantees.

Alternatives retained for future approval: independently qualified GPU acceleration,
optional cloud render services and encoded proxies. None is shipped by this decision.
