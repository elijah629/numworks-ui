/* Keep EADK metadata as separate sections. Merge function/data sections to
 * remove thousands of repeated names and section headers in the relocatable
 * NWA. nwlink still performs the final device-address relocation. */
SECTIONS {
 .rodata.eadk_app_name : { KEEP(*(.rodata.eadk_app_name)) }
 .rodata.eadk_api_level : { KEEP(*(.rodata.eadk_api_level)) }
 .rodata.eadk_app_icon : { KEEP(*(.rodata.eadk_app_icon)) }
 .text : { *(.text .text.*) }
 .rodata : { *(.rodata .rodata.*) }
 .data : { *(.data .data.*) }
 .bss : { *(.bss .bss.*) }
 .ARM.exidx : { *(.ARM.exidx .ARM.exidx.*) }
 /DISCARD/ : { *(.comment .note.GNU-stack .debug* .zdebug* .llvmbc .llvmcmd) }
}
