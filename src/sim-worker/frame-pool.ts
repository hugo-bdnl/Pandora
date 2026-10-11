/**
 * Pool of transferable frame buffers (ADR-0007). Buffers leave the Worker by transfer and come back
 * through `release` messages; when the pool is empty a new buffer is allocated and counted
 * (`allocationCount` feeds `stats.bufferAllocCount`: 0 growth after warm-up is the goal).
 */
export class FramePool {
  private readonly free: ArrayBuffer[] = [];
  private allocated = 0;
  readonly byteLength: number;

  constructor(byteLength: number, initialCount: number) {
    if (!Number.isInteger(byteLength) || byteLength < 0 || byteLength % 8 !== 0) throw new RangeError("byteLength must be a non-negative multiple of 8");
    if (!Number.isInteger(initialCount) || initialCount < 0) throw new RangeError("initialCount must be an integer >= 0");
    this.byteLength = byteLength;
    for (let i = 0; i < initialCount; i++) this.free.push(this.allocate());
  }

  /** ArrayBuffer allocations since creation (initial pool included). */
  get allocationCount(): number {
    return this.allocated;
  }

  get freeCount(): number {
    return this.free.length;
  }

  /** A free buffer, or a new one (counted) if none is left. */
  acquire(): ArrayBuffer {
    return this.free.pop() ?? this.allocate();
  }

  /** Gives a buffer back. Returns false (buffer ignored) if its size is not the frame size, e.g. a detached buffer. */
  release(buffer: ArrayBuffer): boolean {
    if (buffer.byteLength !== this.byteLength) return false;
    this.free.push(buffer);
    return true;
  }

  private allocate(): ArrayBuffer {
    this.allocated++;
    return new ArrayBuffer(this.byteLength);
  }
}
