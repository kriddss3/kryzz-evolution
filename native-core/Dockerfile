# Build only from a dedicated directory with these two Linux executables.
# Pass a trusted, locally pinned BASE with glibc, libgcc, /bin/sh and wc.
# The empty default intentionally lacks a runtime and cannot pass the probe.
ARG BASE=scratch
FROM ${BASE}
COPY --chmod=0755 opencode /usr/local/bin/opencode
COPY --chmod=0755 kryzz-native-worker /usr/local/bin/kryzz-native-worker
USER 65534:65534
