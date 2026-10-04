import { useEffect, useState } from "react";
import { getSignInStep, type SignInStep } from "../lib/auth";
import { furthestStep } from "../lib/loading";

const SIGN_IN_STEP_INTERVAL_MS = 100;

export function useSignInStep(active: boolean): SignInStep | null {
  const [step, setStep] = useState<SignInStep | null>(null);

  useEffect(() => {
    if (!active) return;
    let stopped = false;
    const ask = () => {
      getSignInStep()
        .then((next) => {
          if (!stopped) setStep((reached) => furthestStep(reached, next));
        })
        .catch(() => undefined);
    };
    ask();
    const timer = setInterval(ask, SIGN_IN_STEP_INTERVAL_MS);
    return () => {
      stopped = true;
      clearInterval(timer);
      setStep(null);
    };
  }, [active]);

  return active ? step : null;
}
