STRATUM ?= $(HOME)/.wine32/drive_c/Program Files/Stratum
HELPDECO ?= helpdeco

.PHONY: all corpus help help-installlang texts icons check core clean

all: lang texts check

## copy library, samples, templates and help out of an installed Stratum
corpus:
	tools/import_corpus.sh "$(STRATUM)"

## decompile SC3.HLP into docs/help and rebuild the merged function reference
help:
	tools/decompile_help.sh "$(HELPDECO)"

## copy the built help (docs/help) to the per-user data dir the installed app searches
help-install:
	@test -d docs/help/topics || { echo "run 'make help' first"; exit 1; }
	@tools/help_install.sh

## compiler tables -> docs/lang/{builtins,operators,constants,tdl}.json, then our reference
## (docs/lang/ref) -> app/src/lang-data.json
lang:
	python3 tools/tpl2json.py fixtures/template docs/lang fixtures/library
	python3 tools/gen_constants.py docs/lang/constants.json core/src/runtime/constants.rs
	python3 tools/gen_langdata.py
	@test -f docs/help/functions.json && \
	    python3 tools/merge_functions.py docs/lang/builtins.json docs/help/functions.json docs/help || \
	    echo "docs/help/functions.json missing - the optional original reference is skipped"

## model text of every image -> docs/corpus
texts:
	python3 tools/extract_texts.py fixtures docs/corpus

## icon sheets -> PNG
icons:
	python3 tools/dbm2png.py --all fixtures/ICONS docs/icons

## parse every binary file in the corpus, then look for unknown identifiers
check:
	python3 tools/cls_dump.py --scan fixtures
	python3 tools/spj_dump.py --scan fixtures
	python3 tools/check_corpus.py docs/corpus docs/lang
	python3 tools/check_functions.py

## build the Rust core and run its tests on the corpus
core:
	cd core && cargo build --release && cargo test --release

clean:
	rm -rf docs/corpus docs/icons
