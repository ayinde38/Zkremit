f#!/usr/bin/env bash

# =============================================================================
# ZKRemit — Developer Setup Script
# =============================================================================
# This script checks for and installs all tools needed to work on ZKRemit.
# It covers: Homebrew, Node.js, pnpm, Rust, Stellar CLI, circom, snarkjs
#
# Supported: macOS, Linux (Ubuntu/Debian)
# Usage: bash scripts/setup.sh
# =============================================================================

set -e

# ── Colours ──────────────────────────────────────────────────────────────────
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
BOLD='\033[1m'
RESET='\033[0m'

# ── Helpers ───────────────────────────────────────────────────────────────────
print_header() {
  echo ""
  echo -e "${BLUE}${BOLD}========================================${RESET}"
  echo -e "${BLUE}${BOLD}  $1${RESET}"
  echo -e "${BLUE}${BOLD}========================================${RESET}"
  echo ""
}

print_step() {
  echo -e "${BOLD}▶ $1${RESET}"
}

print_ok() {
  echo -e "${GREEN}✔ $1${RESET}"
}

print_warn() {
  echo -e "${YELLOW}⚠ $1${RESET}"
}

print_error() {
  echo -e "${RED}✘ $1${RESET}"
}

print_info() {
  echo -e "  ${BLUE}→${RESET} $1"
}

command_exists() {
  command -v "$1" &>/dev/null
}

# ── OS Detection ──────────────────────────────────────────────────────────────
detect_os() {
  if [[ "$OSTYPE" == "darwin"* ]]; then
    OS="macos"
  elif [[ "$OSTYPE" == "linux-gnu"* ]]; then
    if command_exists apt-get; then
      OS="ubuntu"
    else
      print_error "Unsupported Linux distribution. This script supports Ubuntu/Debian and macOS."
      exit 1
    fi
  else
    print_error "Unsupported OS: $OSTYPE. This script supports macOS and Ubuntu/Debian Linux."
    exit 1
  fi
}

# ── Welcome ───────────────────────────────────────────────────────────────────
clear
echo ""
echo -e "${BOLD}███████╗██╗  ██╗██████╗ ███████╗███╗   ███╗██╗████████╗${RESET}"
echo -e "${BOLD}╚══███╔╝██║ ██╔╝██╔══██╗██╔════╝████╗ ████║██║╚══██╔══╝${RESET}"
echo -e "${BOLD}  ███╔╝ █████╔╝ ██████╔╝█████╗  ██╔████╔██║██║   ██║   ${RESET}"
echo -e "${BOLD} ███╔╝  ██╔═██╗ ██╔══██╗██╔══╝  ██║╚██╔╝██║██║   ██║   ${RESET}"
echo -e "${BOLD}███████╗██║  ██╗██║  ██║███████╗██║ ╚═╝ ██║██║   ██║   ${RESET}"
echo -e "${BOLD}╚══════╝╚═╝  ╚═╝╚═╝  ╚═╝╚══════╝╚═╝     ╚═╝╚═╝   ╚═╝   ${RESET}"
echo ""
echo -e "${BOLD}  ZK-powered remittance payment links on Stellar${RESET}"
echo -e "  Developer Setup Script"
echo ""
echo -e "  This script will install everything you need to contribute to ZKRemit."
echo -e "  It will ${YELLOW}not${RESET} modify anything outside of standard tool installations."
echo ""
read -p "  Press Enter to continue or Ctrl+C to cancel..."

detect_os
print_info "Detected OS: $OS"

# =============================================================================
# 1. HOMEBREW (macOS only)
# =============================================================================
if [[ "$OS" == "macos" ]]; then
  print_header "1/8  Homebrew"
  if command_exists brew; then
    print_ok "Homebrew already installed ($(brew --version | head -1))"
  else
    print_step "Installing Homebrew..."
    /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
    print_ok "Homebrew installed"
  fi
fi

# =============================================================================
# 2. NODE.JS (>= 20)
# =============================================================================
print_header "2/8  Node.js (>= 20)"

install_node() {
  print_step "Installing Node.js v20 LTS..."
  if [[ "$OS" == "macos" ]]; then
    brew install node@20
    brew link node@20 --force --overwrite
  else
    curl -fsSL https://deb.nodesource.com/setup_20.x | sudo -E bash -
    sudo apt-get install -y nodejs
  fi
}

if command_exists node; then
  NODE_VERSION=$(node --version | sed 's/v//' | cut -d. -f1)
  if [[ "$NODE_VERSION" -ge 20 ]]; then
    print_ok "Node.js already installed ($(node --version))"
  else
    print_warn "Node.js $(node --version) is installed but ZKRemit requires >= v20"
    install_node
    print_ok "Node.js updated ($(node --version))"
  fi
else
  install_node
  print_ok "Node.js installed ($(node --version))"
fi

# =============================================================================
# 3. PNPM
# =============================================================================
print_header "3/8  pnpm (package manager)"

if command_exists pnpm; then
  print_ok "pnpm already installed ($(pnpm --version))"
else
  print_step "Installing pnpm..."
  npm install -g pnpm
  print_ok "pnpm installed ($(pnpm --version))"
fi

# =============================================================================
# 4. RUST
# =============================================================================
print_header "4/8  Rust + Cargo"

if command_exists rustc; then
  print_ok "Rust already installed ($(rustc --version))"
  print_step "Updating Rust toolchain..."
  rustup update stable
  print_ok "Rust toolchain up to date"
else
  print_step "Installing Rust via rustup..."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
  # Load cargo into current shell session
  source "$HOME/.cargo/env"
  print_ok "Rust installed ($(rustc --version))"
fi

# Ensure wasm32 target is available (needed to compile Soroban contracts)
print_step "Adding wasm32-unknown-unknown target..."
rustup target add wasm32-unknown-unknown
print_ok "wasm32-unknown-unknown target ready"

# =============================================================================
# 5. STELLAR CLI
# =============================================================================
print_header "5/8  Stellar CLI"

if command_exists stellar; then
  print_ok "Stellar CLI already installed ($(stellar --version 2>&1 | head -1))"
else
  print_step "Installing Stellar CLI..."
  if [[ "$OS" == "macos" ]]; then
    # Install via cargo (most reliable cross-platform method)
    cargo install --locked stellar-cli --features opt
  else
    cargo install --locked stellar-cli --features opt
  fi
  print_ok "Stellar CLI installed ($(stellar --version 2>&1 | head -1))"
fi

# =============================================================================
# 6. CIRCOM
# =============================================================================
print_header "6/8  circom (ZK circuit compiler)"

if command_exists circom; then
  print_ok "circom already installed ($(circom --version))"
else
  print_step "Installing circom via cargo..."
  cargo install circom
  print_ok "circom installed ($(circom --version))"
fi

# =============================================================================
# 7. SNARKJS
# =============================================================================
print_header "7/8  snarkjs (Groth16 proof generation)"

if command_exists snarkjs; then
  print_ok "snarkjs already installed ($(snarkjs --version 2>&1))"
else
  print_step "Installing snarkjs globally..."
  npm install -g snarkjs
  print_ok "snarkjs installed"
fi

# =============================================================================
# 8. PROJECT DEPENDENCIES
# =============================================================================
print_header "8/8  ZKRemit project dependencies"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"

print_step "Installing Node dependencies..."
cd "$PROJECT_ROOT"
pnpm install
print_ok "Node dependencies installed"

# =============================================================================
# ENV FILE
# =============================================================================
if [[ ! -f "$PROJECT_ROOT/.env.local" ]]; then
  print_step "Creating .env.local from .env.example..."
  cp "$PROJECT_ROOT/.env.example" "$PROJECT_ROOT/.env.local"
  print_warn ".env.local created — open it and fill in any values you need"
else
  print_ok ".env.local already exists"
fi

# =============================================================================
# DONE
# =============================================================================
print_header "Setup Complete"

echo -e "  ${GREEN}${BOLD}Everything is installed. Here's what you have:${RESET}"
echo ""
echo -e "  $(print_info "Node.js:      $(node --version)")"
echo -e "  $(print_info "pnpm:         $(pnpm --version)")"
echo -e "  $(print_info "Rust:         $(rustc --version)")"
echo -e "  $(print_info "Stellar CLI:  $(stellar --version 2>&1 | head -1)")"
echo -e "  $(print_info "circom:       $(circom --version)")"
echo -e "  $(print_info "snarkjs:      $(snarkjs --version 2>&1)")"
echo ""
echo -e "  ${BOLD}Next steps:${RESET}"
echo ""
echo -e "  1. Fill in ${YELLOW}.env.local${RESET} with your Stellar Testnet values"
echo -e "  2. Run ${YELLOW}pnpm dev${RESET} to start the frontend"
echo -e "  3. See ${YELLOW}contracts/README.md${RESET} to build and deploy the Soroban contract"
echo -e "  4. See ${YELLOW}CONTRIBUTING.md${RESET} to pick an issue and start contributing"
echo ""
echo -e "  ${BLUE}Repo:${RESET} https://github.com/ayinde38/Zkremit"
echo ""
