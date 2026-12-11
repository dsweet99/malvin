description: Strategies for tests, metrics, and falsification

Subject tests and metrics to falsification just as you subject hypotheses to falsification.

- **Test the test (severe testing):** A passing test is strong evidence only when a defective system would likely fail that test. Use mutation testing (injecting deliberate defects) to verify that the test catches defects.
- **Eliminate alternatives (strong inference):** List competing hypotheses and design tests that rule out at least one hypothesis.
- **Amplify differences:** Separate typical-performance benchmarks from diagnostic tests; use extreme or optimized inputs where competing hypotheses make divergent predictions.
- **Test relationships (metamorphic testing):** When computing the exact answer is impractical, check required relationships across outputs, such as invariance, symmetry, conservation, or monotonicity.
- **Work backward from decisions:** Choose metrics that approximate the outcome difference with and without a change. Try to improve each metric while worsening the system, and close every loophole you find.
- **Set practical thresholds:** Before interpreting results, set the smallest effect size that would change your decision. Allow four outcomes: meaningfully better, meaningfully worse, practically equivalent, or insufficient evidence.
- **Shrink failures:** Reduce any failure to a minimal counterexample, probe boundaries and input combinations, and save that counterexample as a regression test.
- **Order by information per cost:** Progress from cheap to expensive—thought experiments, small synthetic cases, targeted tests, benchmarks, then production—and stop once you can decide.
- **Calibrate the suite:** Evaluate new tests against a library of known defects, add tests for missed defects, and prune redundant tests. Keep independent real-world checks for unknown defects.
