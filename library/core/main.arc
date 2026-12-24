{
    type: type,
    is_null: |x| x == null,
    is_boolean: |x| type(x) == "boolean",
    is_number: |x| type(x) == "number",
    is_string: |x| type(x) == "string",
    is_list: |x| type(x) == "list",
    is_record: |x| type(x) == "record",
    is_function: |x| type(x) == "function",
    is_arcanum: |x| type(x) == "arcanum",

    error: error,
    require: |condition, message, value| if condition then value else error(message),

    function: <./function.arc>,
    list: <./list.arc>,
    record: <./record.arc>,
    number: <./number.arc>,
    string: <./string.arc>,
} where {
    type = <native/type>,
    error = <native/error>,
}
