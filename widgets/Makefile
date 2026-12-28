# builds the two small native parts into frontend/native/build, where the program looks for them
all:
	$(MAKE) -C frontend/native
test: all
	cd frontend && PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tests
clean:
	rm -rf frontend/native/build
.PHONY: all test clean
