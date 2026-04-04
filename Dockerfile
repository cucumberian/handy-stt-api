FROM debian:bookworm-slim AS builder

RUN apt-get update && apt-get install -y \
    curl pkg-config libssl-dev build-essential \
    && rm -rf /var/lib/apt/lists/*

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y

ENV PATH="/root/.cargo/bin:$PATH"

RUN mkdir -p /opt/onnxruntime && \
    curl -L -o /tmp/onnxruntime.tgz "https://github.com/microsoft/onnxruntime/releases/download/v1.24.1/onnxruntime-linux-x64-1.24.1.tgz" && \
    tar xzf /tmp/onnxruntime.tgz -C /opt/onnxruntime --strip-components=1 && \
    rm /tmp/onnxruntime.tgz

ENV ORT_LIB_LOCATION=/opt/onnxruntime/lib
ENV ORT_PREFER_DYNAMIC_LINK=1

WORKDIR /app
COPY . .

RUN cargo build --release

FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y \
    curl libssl3 ca-certificates ffmpeg \
    && rm -rf /var/lib/apt/lists/*

ENV ORT_LIB_LOCATION=/opt/onnxruntime/lib
ENV LD_LIBRARY_PATH=/opt/onnxruntime/lib:$LD_LIBRARY_PATH
ENV ORT_PREFER_DYNAMIC_LINK=1

RUN mkdir -p /opt/onnxruntime && \
    curl -L -o /tmp/onnxruntime.tgz "https://github.com/microsoft/onnxruntime/releases/download/v1.24.1/onnxruntime-linux-x64-1.24.1.tgz" && \
    tar xzf /tmp/onnxruntime.tgz -C /opt/onnxruntime --strip-components=1 && \
    rm /tmp/onnxruntime.tgz

COPY --from=builder /app/target/release/handy-stt-api /usr/local/bin/handy-stt-api

RUN mkdir -p /data/models

EXPOSE 3000

ENTRYPOINT ["handy-stt-api"]
CMD ["--model", "parakeet-tdt-0.6b-v3", "--host", "0.0.0.0", "--port", "3000"]
