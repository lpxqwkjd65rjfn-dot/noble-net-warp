# Noble-Net v1.2.0 eBPF/XDP Makefile
CLANG ?= clang
ARCH  := $(shell uname -m | sed 's/x86_64/x86/;s/aarch64/arm64/')

all: noble_net_xdp.o

noble_net_xdp.o: noble_net_xdp.c
	$(CLANG) -O2 -g -target bpf -D__TARGET_ARCH_$(ARCH) -Wall -c $< -o $@

clean:
	rm -f noble_net_xdp.o
