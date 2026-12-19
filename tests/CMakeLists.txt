add_executable(tst_lrcparser tst_lrcparser.cpp)
target_link_libraries(tst_lrcparser PRIVATE waves_core Qt6::Test)
add_test(NAME lrcparser COMMAND tst_lrcparser)
