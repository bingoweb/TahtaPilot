# Pardus ETAP 23 test image: Pardus 23 base + the official ETAP repository,
# with the desktop applications ETAP installs on smart boards (eta-cinnamon-desktop
# recommends: LibreOffice, OnlyOffice, VLC, Firefox ESR, WebKitGTK, GStreamer, fonts).
# Hardware, boot and touch-driver packages are excluded; they cannot run in a container.
FROM pardus/yirmiuc:23.5

ENV DEBIAN_FRONTEND=noninteractive LANG=tr_TR.UTF-8 LC_ALL=tr_TR.UTF-8

RUN echo 'deb http://depo.etap.org.tr/etap yirmiuc main contrib non-free non-free-firmware' \
      > /etc/apt/sources.list.d/etap.list \
 && apt-get update \
 && apt-get install -y --no-install-recommends locales ca-certificates \
 && sed -i 's/^# *tr_TR.UTF-8/tr_TR.UTF-8/' /etc/locale.gen && locale-gen \
 && apt-get install -y --no-install-recommends \
      libreoffice libreoffice-l10n-tr libreoffice-gtk3 \
      vlc celluloid evince firefox-esr firefox-esr-l10n-tr \
      libwebkit2gtk-4.1-0 webkit2gtk-driver webp-pixbuf-loader ffmpegthumbnailer \
      gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-tools \
      fonts-maarif fonts-noto-color-emoji fonts-ubuntu hunspell-tr \
      xvfb xauth dbus-x11 file \
 && rm -rf /var/lib/apt/lists/*

# libwebkit2gtk-4.1-0 *recommends* these media plugins. ETAP installs recommends
# (apt default), so a real board has them; the layer above used --no-install-recommends.
# Without gstreamer1.0-libav, H.264 MP4 does not decode (measured 2026-10-29).
RUN apt-get update \
 && apt-get install -y --no-install-recommends gstreamer1.0-libav gstreamer1.0-plugins-bad gstreamer1.0-gl \
 && rm -rf /var/lib/apt/lists/*

# Same shape as a board: an unprivileged teacher session user.
RUN useradd -m -s /bin/bash ogretmen
