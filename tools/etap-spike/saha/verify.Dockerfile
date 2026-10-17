FROM debian:12-slim
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install --yes --no-install-recommends ca-certificates libwebkit2gtk-4.1-0 libgtk-3-0 xvfb xauth dbus-x11 && useradd --create-home --uid 1000 fieldtester
