# Proof exceptions

Adding a line to `rattle/exceptions.txt` weakens what Rattle proves, so reviewers must attest the `trust_boundary` Ask first gate, name each added line and explain why it is needed.
This requires a maintainer’s pick before landing. Removals alone, and lines that only follow a renamed file, need no attestation.
