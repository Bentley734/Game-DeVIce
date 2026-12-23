
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <stdbool.h>

#include "snes.h"
#include "cart.h"
#include "ppu.h"
#include "dsp.h"
#include "statehandler.h"

static const int stateVersion = 2;
/*
1: initial version
2: change snes->cycles/syncCycle to uint64
*/

typedef struct CartHeader {
  char name[22];
  uint8_t mapMode;
  uint8_t chipset;
  uint8_t ramExponent;
  uint8_t region;
  uint8_t extendedChip;
  unsigned score;
} CartHeader;

static CartHeader readHeader(const uint8_t* data, int length, int location);

enum snes_rom_status snes_loadRom(Snes* snes, const uint8_t* data, int length) {
  if ((length & 0x7fff) == 0x200) { // copier header
    data += 0x200;
    length -= 0x200;
  }
  if (length < 0x8000 || length > 0x800000) return snes_rom_invalid;

  static const int headerLocations[] = {0x7fc0, 0xffc0, 0x40ffc0};
  CartHeader selected = {0};
  int map = 0;
  for (int i = 0; i < 3; i++) {
    CartHeader candidate = readHeader(data, length, headerLocations[i]);
    if (candidate.score && (candidate.mapMode & 0x0f) == (i == 2 ? 5 : i))
      candidate.score += 5;
    if (candidate.score >= selected.score) { // favour extended HiROM on a tie
      selected = candidate;
      map = i + 1;
    }
  }
  if (!selected.score) return snes_rom_invalid;

  const unsigned mode = selected.mapMode & 0x0f;
  const bool plain = selected.chipset <= 2 && mode == (map == 3 ? 5u : (unsigned)(map - 1));
  const bool cx4 = selected.chipset == 0xf3 && selected.extendedChip == 0x10 && map == 1;
  if (!plain && !cx4) return snes_rom_unsupported;

  // Mirror the ROM data up to the next power of two for bank wrapping.
  int newLength = 0x8000;
  while (length > newLength) newLength *= 2;
  uint8_t* rom = malloc(newLength);
  if (!rom) return snes_rom_memory;
  memcpy(rom, data, length);
  for (int block = 1; length < newLength; block *= 2) {
    if (length & block) {
      memcpy(rom + length, rom + length - block, block);
      length += block;
    }
  }

  const int ramSize = plain && selected.chipset && selected.ramExponent
    ? 0x400 << selected.ramExponent : 0;
  if (!cart_load(snes->cart, cx4 ? 4 : map, rom, newLength, ramSize, selected.chipset == 2)) {
    free(rom);
    return snes_rom_memory;
  }
  snes->ramFill = 0;
  if (!strcmp(selected.name, "DEATH BRADE") || !strcmp(selected.name, "POWERDRIVE"))
    snes->ramFill = 0xff;
  if (!strcmp(selected.name, "ASHITANO JOE") || !strcmp(selected.name, "SUCCESS JOE"))
    snes->ramFill = 0x3f;
  snes->palTiming = (selected.region >= 2 && selected.region <= 0xc) || selected.region == 0x11;
  snes_reset(snes, true);
  return snes_rom_ok;
}

void snes_setButtonState(Snes* snes, int player, int button, bool pressed) {
  // set key in controller
  if(player == 1) {
    if(pressed) {
      snes->input1->currentState |= 1 << button;
    } else {
      snes->input1->currentState &= ~(1 << button);
    }
  } else {
    if(pressed) {
      snes->input2->currentState |= 1 << button;
    } else {
      snes->input2->currentState &= ~(1 << button);
    }
  }
}

void snes_setPixels(Snes* snes, uint8_t* pixelData) {
  // size is 4 (rgba) * 512 (w) * 480 (h)
  ppu_putPixels(snes->ppu, pixelData);
}

void snes_setSamples(Snes* snes, int16_t* sampleData, int samplesPerFrame) {
  // size is 2 (int16) * 2 (stereo) * samplesPerFrame
  // sets samples in the sampleData
  dsp_getSamples(snes->apu->dsp, sampleData, samplesPerFrame);
}

int snes_saveBattery(Snes* snes, uint8_t* data) {
  int size = 0;
  cart_handleBattery(snes->cart, true, data, &size);
  return size;
}

bool snes_loadBattery(Snes* snes, uint8_t* data, int size) {
  return cart_handleBattery(snes->cart, false, data, &size);
}

int snes_saveState(Snes* snes, uint8_t* data) {
  StateHandler* sh = sh_init(true, NULL, 0);
  uint32_t id = 0x4653534c; // 'LSSF' LakeSnes State File
  uint32_t version = stateVersion;
  sh_handleInts(sh, &id, &version, &version, NULL); // second version to be overridden by length
  cart_handleTypeState(snes->cart, sh);
  // save data
  snes_handleState(snes, sh);
  // store
  sh_placeInt(sh, 8, sh->offset);
  if(data != NULL) memcpy(data, sh->data, sh->offset);
  int size = sh->offset;
  sh_free(sh);
  return size;
}

bool snes_loadState(Snes* snes, uint8_t* data, int size) {
  StateHandler* sh = sh_init(false, data, size);
  uint32_t id = 0, version = 0, length = 0;
  sh_handleInts(sh, &id, &version, &length, NULL);
  bool cartMatch = cart_handleTypeState(snes->cart, sh);
  if(id != 0x4653534c || version != stateVersion || length != size || !cartMatch) {
    sh_free(sh);
    return false;
  }
  // load data
  snes_handleState(snes, sh);
  // finish
  sh_free(sh);
  return true;
}

static CartHeader readHeader(const uint8_t* data, int length, int location) {
  CartHeader header = {0};
  if (length < location + 0x40) return header;

  const uint8_t* bytes = data + location;
  const unsigned speed = bytes[0x15] >> 4;
  const unsigned mode = bytes[0x15] & 0x0f;
  const unsigned reset = bytes[0x3c] | (bytes[0x3d] << 8);
  if ((speed != 2 && speed != 3) || (mode > 5 && mode != 0xa) ||
      bytes[0x17] > 13 || bytes[0x18] > 8 || bytes[0x19] > 0x14 || reset < 0x8000)
    return header;

  const int opcodeOffset = location + 0x40 - 0x8000 + (reset & 0x7fff);
  const uint8_t opcode = data[opcodeOffset];
  const unsigned checksum = bytes[0x1e] | (bytes[0x1f] << 8);
  const unsigned complement = bytes[0x1c] | (bytes[0x1d] << 8);
  header.score = 1;
  if (checksum + complement == 0xffff) header.score += 8;
  if (opcode == 0x78 || opcode == 0x18) header.score += 6; // sei or clc
  if (opcode == 0x4c || opcode == 0x5c || opcode == 0x9c) header.score += 3;
  header.mapMode = bytes[0x15];
  header.chipset = bytes[0x16];
  header.ramExponent = bytes[0x18];
  header.region = bytes[0x19];
  if (bytes[0x1a] == 0x33 || bytes[0x14] == 0) header.extendedChip = bytes[-1];
  memcpy(header.name, bytes, sizeof(header.name) - 1);
  for (unsigned len = sizeof(header.name) - 1; len && header.name[len - 1] == ' '; len--)
    header.name[len - 1] = 0;
  return header;
}
