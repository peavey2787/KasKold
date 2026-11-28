# NIST SP 800-90B EntropyAssessment reference tool, pinned to release v1.1.8.
# Used only to analyse E-12 captures; it is never part of any firmware or app build.
# Build: docker build -t kaskold-nist-90b:v1.1.8 entropy-characterization/nist
FROM ubuntu:24.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates git g++ make libbz2-dev libdivsufsort-dev libjsoncpp-dev \
      libssl-dev libmpfr-dev libgmp-dev && rm -rf /var/lib/apt/lists/*
ARG NIST_COMMIT=68ed165fd7a3eeef26b87a546ba23f338e82a3f3
RUN git clone https://github.com/usnistgov/SP800-90B_EntropyAssessment.git /opt/ea \
 && cd /opt/ea && git checkout --detach "$NIST_COMMIT" && test "$(git rev-parse HEAD)" = "$NIST_COMMIT" \
 && cd cpp && make -j"$(nproc)" non_iid restart iid
WORKDIR /data
