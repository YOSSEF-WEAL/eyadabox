/** Each consumer owns a guard. Cleanup and subsequent loads invalidate older work. */
export class LatestRequest {
  private version = 0;
  cancel() {
    this.version++;
  }
  async run<T>(
    load: () => Promise<T>,
    success: (value: T) => void,
    failure: () => void,
    settled: () => void,
  ) {
    const version = ++this.version;
    try {
      const value = await load();
      if (version === this.version) success(value);
    } catch {
      if (version === this.version) failure();
    } finally {
      if (version === this.version) settled();
    }
  }
}
