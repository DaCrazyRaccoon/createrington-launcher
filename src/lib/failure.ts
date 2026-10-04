export interface Failure<Kind extends string = string> {
  kind: Kind;
  message: string;
}

export function isFailure<T extends Failure>(error: unknown): error is T {
  return (
    typeof error === "object" &&
    error !== null &&
    "kind" in error &&
    "message" in error
  );
}
