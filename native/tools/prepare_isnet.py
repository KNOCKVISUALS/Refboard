"""Reproduce assets/isnet.onnx from the upstream model listed in THIRD-PARTY-NOTICES.

Run with Python, numpy and onnx. The Rust app has no Python dependency.
"""
from argparse import ArgumentParser
from pathlib import Path
import hashlib

import numpy as np
import onnx
from onnx import helper, numpy_helper

SOURCE = "60920e99c45464f2ba57bee2ad08c919a52bbf852739e96947fbb4358c0d964a"


def convert(source, destination):
    data = source.read_bytes()
    if hashlib.sha256(data).hexdigest() != SOURCE:
        raise ValueError("Expected the original isnet-general-use.onnx from rembg.")
    model = onnx.load_model_from_string(data)
    del data
    graph = model.graph

    required = {graph.output[0].name}
    nodes = []
    for node in reversed(graph.node):
        if not required.intersection(node.output):
            continue
        node.doc_string = ""
        if node.op_type == "Constant":
            tensor = node.attribute[0].t
            shape = numpy_helper.to_array(tensor)
            if shape.size == 2:
                tensor.CopyFrom(numpy_helper.from_array(shape * 3 // 4))
        nodes.append(node)
        required.update(node.input)

    weights, casts = [], []
    for weight in graph.initializer:
        if weight.name not in required:
            continue
        array = numpy_helper.to_array(weight)
        if array.dtype == np.float32 and array.size > 1024:
            name = weight.name + "_half"
            weights.append(numpy_helper.from_array(array.astype(np.float16), name))
            casts.append(helper.make_node("Cast", [name], [weight.name], to=onnx.TensorProto.FLOAT))
        else:
            weights.append(weight)
    del graph.initializer[:]
    graph.initializer.extend(weights)
    del graph.node[:]
    graph.node.extend(casts + nodes[::-1])
    del graph.output[1:]
    del graph.value_info[:]
    for port in [graph.input[0], graph.output[0]]:
        for dim in port.type.tensor_type.shape.dim[2:]:
            dim.dim_value = 768
    onnx.checker.check_model(model)
    onnx.save(model, destination)


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    convert(args.source, args.destination)
