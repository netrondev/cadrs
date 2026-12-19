# cadrs_kernel: the solid-modeling layer

The rest of cadrs reaches the B-rep kernel only through the `Kernel` trait and the plain data types
of this crate (`types`, `naming`, `projection`, `query`, `exchange`).

The kernel behind the trait is [cadrt](https://github.com/rvdende/cadrt), a separate program written
in Rattle. `CadrtKernel` (`src/cadrt.rs`, also `DefaultKernel`) starts cadrt's `serve` program
(`$CADRT`, or `cadrt-serve` on the `PATH`) and speaks the line protocol of cadrt's
`docs/PROTOCOL.md` over its standard input and output. cadrs shares no code with cadrt.

Operations the protocol has no request for yet answer `KernelError::Unsupported`. Bodies live in
the cadrt process, and a `BodyId` is the handle it gave.

    cargo test -p cadrs_kernel    # the client against tests/fake_cadrt.py, which checks each request's words
