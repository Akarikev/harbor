FROM ubuntu:24.04
RUN apt-get update && apt-get install -y --no-install-recommends \
    binutils ca-certificates curl gcc git libc6-dev libglib2.0-bin libglib2.0-dev-bin squashfs-tools zstd
RUN useradd -m builder && install -d -o builder /src /build /home/builder/.cargo /home/builder/.cargo/registry
USER builder
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
ENV PATH=/home/builder/.cargo/bin:/usr/bin:/bin
WORKDIR /src
