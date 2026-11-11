import { useEffect, useState } from "react";
import { onSignInStep, type SignInStep } from "@/lib/auth";
import { furthestStep } from "@/lib/loading";

export function useSignInStep(active: boolean): SignInStep | null {
  const [step, setStep] = useState<SignInStep | null>(null);

  useEffect(() => {
    if (!active) return;
    const stop = onSignInStep((next) =>
      setStep((reached) => furthestStep(reached, next)),
    );
    return () => {
      stop();
      setStep(null);
    };
  }, [active]);

  return active ? step : null;
}
