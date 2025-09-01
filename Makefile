gen:
	@cd proto && buf generate
	@cd proto && buf build -o ../src/hello_reflection.binpb
