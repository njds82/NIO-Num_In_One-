#!/bin/bash
# NIO Installation Script for Arch Linux

set -e

echo "Building NIO Daemon..."
cargo build --release -p nio-daemon

echo "Installing binaries to /usr/local/bin/..."
sudo cp target/release/nio-daemon /usr/local/bin/
sudo cp target/release/nio /usr/local/bin/

echo "Setting up systemd user service..."
mkdir -p ~/.config/systemd/user/
cp deploy/nio-daemon.service ~/.config/systemd/user/

systemctl --user daemon-reload
systemctl --user enable --now nio-daemon.service

echo "NIO Installation Complete!"
echo "Use 'nio status' to check daemon state."
