/** Each consumer owns a guard. Cleanup and subsequent loads invalidate older work. */
export class LatestRequest {
  private version = 0;
  cancel() {
    this.version++;
  }
  async run<T>(
    load: () => Promise<T>,
    success: (value: T) => void,
    failure: (error: unknown) => void,
    settled: () => void,
  ) {
    const version = ++this.version;
    try {
      const value = await load();
      if (version === this.version) success(value);
    } catch (error) {
      if (version === this.version) failure(error);
    } finally {
      if (version === this.version) settled();
    }
  }
}
